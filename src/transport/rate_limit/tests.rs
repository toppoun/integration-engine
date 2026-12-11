//! The limiter on Tokio's paused clock: time moves only when every task waits, so each
//! grant time is exact. No sockets here (spec 10.1).

use std::{
    collections::HashSet,
    future::{Future, poll_fn},
    pin::Pin,
    sync::Barrier,
    task::Poll,
    thread,
};

use tokio::{
    sync::mpsc,
    task::{JoinHandle, yield_now},
    time::advance,
};

use super::*;
use crate::transport::{
    Limits,
    retry::{self, Next, RetryAfter},
    test_support::latest_instant,
};

const SECOND: Duration = Duration::from_secs(1);
const MILLI: Duration = Duration::from_millis(1);
const MAX_WAIT: Duration = Duration::from_secs(60);

fn new_state() -> Arc<ConnState> {
    Arc::new(ConnState::new(Instant::now()))
}

fn far() -> Instant {
    Instant::now() + 3600 * SECOND
}

fn bucket(state: &ConnState) -> Bucket {
    *state.bucket.lock().unwrap()
}

async fn acquire(
    state: &ConnState,
    permits: &Arc<Semaphore>,
    not_before: Option<Instant>,
    deadline: Instant,
) -> Result<SendSlot, Refusal> {
    RateLimiter::acquire(
        state,
        permits,
        not_before,
        deadline,
        MAX_WAIT,
        &mut WaitBreakdown::default(),
    )
    .await
}

/// Polls `future` once in this task.
async fn poll_once<F: Future + Unpin>(future: &mut F) -> Poll<F::Output> {
    poll_fn(|cx| Poll::Ready(Pin::new(&mut *future).poll(cx))).await
}

/// Starts `request` in this task and hands it to a new task once it waits (M2). The first
/// poll returns `Pending` only after the request has registered where it waits, a timer
/// or a lock's queue, so requests started one after another queue in that order. The new
/// task's first poll moves the request's wakers to it.
async fn spawn_waiting<T: Send + 'static>(
    request: impl Future<Output = T> + Send + 'static,
) -> JoinHandle<T> {
    let mut request = Box::pin(request);
    assert!(
        poll_once(&mut request).await.is_pending(),
        "the request did not wait"
    );
    tokio::spawn(request)
}

/// Acquires in a task, which drops the slot at once and returns the grant time. Returns
/// once the acquire waits.
async fn spawn_acquire(
    state: &Arc<ConnState>,
    permits: &Arc<Semaphore>,
    not_before: Option<Instant>,
    deadline: Instant,
) -> JoinHandle<Result<Instant, Refusal>> {
    let (state, permits) = (Arc::clone(state), Arc::clone(permits));
    spawn_waiting(async move {
        acquire(&state, &permits, not_before, deadline)
            .await
            .map(|_slot| Instant::now())
    })
    .await
}

async fn settle() {
    for _ in 0..20 {
        yield_now().await;
    }
}

/// Grants in `[times[i], times[j]]` never exceed `5 + ⌊(times[j] − times[i]) / 1 s⌋`.
fn assert_within_rate(times: &[Instant]) {
    for (i, start) in times.iter().enumerate() {
        for (j, end) in times.iter().enumerate().skip(i) {
            let span = end.duration_since(*start).as_secs();
            assert!(
                (j - i + 1) as u64 <= 5 + span,
                "{} grants within {span} s",
                j - i + 1
            );
        }
    }
}

#[test]
fn five_at_once_then_one_a_second() {
    let t0 = Instant::now();
    let deadline = t0 + 3600 * SECOND;
    let mut bucket = Bucket::new(t0);
    for _ in 0..5 {
        assert_eq!(bucket.try_consume(t0, deadline), Decision::Granted);
    }
    assert_eq!(bucket.try_consume(t0, deadline), Decision::NotYet);
    assert_eq!(
        bucket.try_consume(t0 + 999 * MILLI, deadline),
        Decision::NotYet
    );
    assert_eq!(bucket.try_consume(t0 + SECOND, deadline), Decision::Granted);
    assert_eq!(bucket.try_consume(t0 + SECOND, deadline), Decision::NotYet);
    assert_eq!(
        bucket.try_consume(t0 + 2 * SECOND, deadline),
        Decision::Granted
    );
    // Unused for a long time, it is full again: 5, not more.
    let later = t0 + 100 * SECOND;
    for _ in 0..5 {
        assert_eq!(bucket.try_consume(later, deadline), Decision::Granted);
    }
    assert_eq!(bucket.try_consume(later, deadline), Decision::NotYet);
}

#[test]
fn any_window_holds_at_most_five_plus_its_seconds() {
    let t0 = Instant::now();
    let deadline = t0 + 3600 * SECOND;
    let mut bucket = Bucket::new(t0);
    let mut grants = Vec::new();
    let mut now = t0;
    let mut seed = 0x2545_f491_u64;
    for _ in 0..2000 {
        // A deterministic mix of gaps from 0 to 1.5 s, and greedy bursts at each time.
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        now += Duration::from_millis((seed >> 33) % 1500);
        for _ in 0..7 {
            if bucket.try_consume(now, deadline) == Decision::Granted {
                grants.push(now);
            }
        }
    }
    assert!(grants.len() > 1000);
    assert_within_rate(&grants);
}

#[test]
fn the_final_check_refuses_at_the_deadline_without_spending() {
    let t0 = Instant::now();
    let mut bucket = Bucket::new(t0);
    let deadline = t0 + SECOND;
    assert_eq!(bucket.try_consume(deadline, deadline), Decision::Expired);
    assert_eq!((bucket.tat, bucket.granted), (t0, 0));
    assert_eq!(
        bucket.try_consume(deadline - Duration::from_nanos(1), deadline),
        Decision::Granted
    );
}

#[test]
fn a_cooldown_blocks_from_its_recording_until_its_end() {
    let t0 = Instant::now();
    let deadline = t0 + 3600 * SECOND;
    let mut bucket = Bucket::new(t0);
    bucket.record_429(t0, Some(10 * SECOND));
    let end = t0 + 10 * SECOND;
    assert_eq!(bucket.cooldown, Cooldown::Until(end));
    for at in [t0, t0 + 5 * SECOND, end - Duration::from_nanos(1)] {
        assert_eq!(bucket.try_consume(at, deadline), Decision::NotYet);
    }
    assert_eq!(bucket.ready_at(t0), Ready::At(end, Cause::Cooldown));
    // Exactly one send at the end, then one a second.
    assert_eq!(bucket.try_consume(end, deadline), Decision::Granted);
    assert_eq!(bucket.try_consume(end, deadline), Decision::NotYet);
    assert_eq!(
        bucket.try_consume(end + SECOND, deadline),
        Decision::Granted
    );
    assert_eq!(bucket.try_consume(end + SECOND, deadline), Decision::NotYet);
    // Unused long enough after the cooldown, the burst of 5 is back, not more.
    let idle = end + 100 * SECOND;
    for _ in 0..5 {
        assert_eq!(bucket.try_consume(idle, deadline), Decision::Granted);
    }
    assert_eq!(bucket.try_consume(idle, deadline), Decision::NotYet);
}

#[test]
fn a_cooldown_never_shortens_what_is_recorded() {
    let t0 = Instant::now();
    let deadline = t0 + 3600 * SECOND;

    // A later 429 with a shorter wait keeps the longer cooldown.
    let mut bucket = Bucket::new(t0);
    bucket.record_429(t0, Some(30 * SECOND));
    bucket.record_429(t0 + SECOND, Some(5 * SECOND));
    assert_eq!(bucket.cooldown, Cooldown::Until(t0 + 30 * SECOND));
    bucket.record_429(t0 + 2 * SECOND, Some(40 * SECOND));
    assert_eq!(bucket.cooldown, Cooldown::Until(t0 + 42 * SECOND));

    // A `tat` past the end plus τ is kept, so the end alone does not allow a send.
    let mut busy = Bucket::new(t0);
    busy.tat = t0 + 20 * SECOND;
    busy.record_429(t0, Some(10 * SECOND));
    assert_eq!(busy.tat, t0 + 20 * SECOND);
    assert_eq!(
        busy.try_consume(t0 + 10 * SECOND, deadline),
        Decision::NotYet
    );
    assert_eq!(
        busy.ready_at(t0 + 10 * SECOND),
        Ready::At(t0 + 16 * SECOND, Cause::RateLimit)
    );
    assert_eq!(
        busy.try_consume(t0 + 16 * SECOND, deadline),
        Decision::Granted
    );

    // A wait over 60 s is kept in full.
    let mut long = Bucket::new(t0);
    long.record_429(t0, Some(3600 * SECOND));
    assert_eq!(long.cooldown, Cooldown::Until(t0 + 3600 * SECOND));

    // Until restart wins over everything after it.
    let mut forever = Bucket::new(t0);
    forever.record_429(t0, None);
    forever.record_429(t0, Some(SECOND));
    assert_eq!(forever.cooldown, Cooldown::UntilRestart);
    assert_eq!(forever.ready_at(t0 + 7200 * SECOND), Ready::Never);
    assert_eq!(forever.try_consume(t0, deadline), Decision::Refused);
}

#[test]
fn overflows_stop_the_connection_instead_of_panicking() {
    let latest = latest_instant();

    // `tat + T` past the end of time.
    let mut at_the_end = Bucket::new(latest);
    let now = latest - SECOND;
    assert_eq!(at_the_end.try_consume(now, latest), Decision::Refused);
    assert_eq!(at_the_end.cooldown, Cooldown::UntilRestart);

    // `end + τ` past the end of time.
    let mut late = Bucket::new(latest);
    assert!(!late.record_429(latest, Some(Duration::ZERO)));
    assert_eq!(late.cooldown, Cooldown::UntilRestart);

    // Recording time + wait past the end of time: reported, so the caller can report the
    // `Retry-After` as unrepresentable (L1).
    let t0 = Instant::now();
    let mut huge = Bucket::new(t0);
    assert!(!huge.record_429(t0, Some(Duration::MAX)));
    assert_eq!(huge.cooldown, Cooldown::UntilRestart);

    // A cooldown already recorded is not shortened by an overflow either.
    let mut cooling = Bucket::new(t0);
    assert!(cooling.record_429(t0, Some(10 * SECOND)));
    assert!(!cooling.record_429(t0, Some(Duration::MAX)));
    assert_eq!(cooling.cooldown, Cooldown::UntilRestart);

    // A 429 with no usable wait stops the Connection on purpose, which is no overflow.
    let mut stopped = Bucket::new(t0);
    assert!(stopped.record_429(t0, None));
    assert_eq!(stopped.cooldown, Cooldown::UntilRestart);
}

#[test]
fn refusals_map_to_codes_and_stop_reasons() {
    use StopReason as S;
    use TransportErrorKind as K;
    let cases = [
        (
            Refusal::Deadline(Stage::Backoff),
            K::DeadlineExceeded,
            Some(S::DeadlineExceeded(Stage::Backoff)),
        ),
        (
            Refusal::Deadline(Stage::Turn),
            K::DeadlineExceeded,
            Some(S::DeadlineExceeded(Stage::Turn)),
        ),
        (
            Refusal::Deadline(Stage::Permit),
            K::DeadlineExceeded,
            Some(S::DeadlineExceeded(Stage::Permit)),
        ),
        (
            Refusal::Deadline(Stage::BeforeSend),
            K::DeadlineExceeded,
            Some(S::DeadlineExceeded(Stage::BeforeSend)),
        ),
        (
            Refusal::Deadline(Stage::RateLimit),
            K::RateLimitWaitExceeded,
            Some(S::DeadlineExceeded(Stage::RateLimit)),
        ),
        (
            Refusal::Deadline(Stage::Cooldown),
            K::CoolingDown,
            Some(S::DeadlineExceeded(Stage::Cooldown)),
        ),
        (
            Refusal::WaitTooLong(Cause::RateLimit),
            K::RateLimitWaitExceeded,
            Some(S::RateLimitWaitExceeded),
        ),
        (
            Refusal::WaitTooLong(Cause::Cooldown),
            K::CoolingDown,
            Some(S::CoolingDown),
        ),
        (Refusal::CoolingDown, K::CoolingDown, Some(S::CoolingDown)),
        (Refusal::Internal, K::Internal, None),
    ];
    for (refusal, kind, stopped) in cases {
        assert_eq!(refusal.first_attempt_error(), kind, "{refusal:?}");
        assert_eq!(refusal.stop_reason(), stopped, "{refusal:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn the_rate_limit_wait_holds_no_permit() {
    let state = new_state();
    let permits = Arc::new(Semaphore::new(1));
    let start = Instant::now();
    for _ in 0..5 {
        drop(acquire(&state, &permits, None, far()).await.unwrap());
    }
    let task = {
        let (state, permits) = (Arc::clone(&state), Arc::clone(&permits));
        spawn_waiting(async move {
            let mut waited = WaitBreakdown::default();
            let slot =
                RateLimiter::acquire(&state, &permits, None, far(), MAX_WAIT, &mut waited).await;
            (slot.map(drop), Instant::now(), waited)
        })
        .await
    };
    advance(500 * MILLI).await;
    assert_eq!(permits.available_permits(), 1);
    let (result, granted_at, waited) = task.await.unwrap();
    assert_eq!(result, Ok(()));
    assert_eq!(granted_at, start + SECOND);
    assert_eq!(waited.rate_limit, SECOND);
    assert_eq!(
        waited.permit + waited.turn + waited.cooldown,
        Duration::ZERO
    );
    assert_eq!(bucket(&state).granted, 6);
}

#[tokio::test(start_paused = true)]
async fn connections_are_independent() {
    let limiter = RateLimiter::new(16);
    let permits = Arc::new(Semaphore::new(16));
    let (a, b) = (ConnectionId::generate(), ConnectionId::generate());
    let first = limiter.state(a).unwrap();
    for _ in 0..5 {
        drop(acquire(&first, &permits, None, far()).await.unwrap());
    }
    let second = limiter.state(b).unwrap();
    let start = Instant::now();
    for _ in 0..5 {
        drop(acquire(&second, &permits, None, far()).await.unwrap());
    }
    assert_eq!(Instant::now(), start);
}

#[tokio::test(start_paused = true)]
async fn waits_over_60_seconds_or_past_the_deadline_are_refused_without_spending() {
    let permits = Arc::new(Semaphore::new(1));
    let now = Instant::now();
    let cases = [
        (
            Cooldown::Until(now + 61 * SECOND),
            now,
            far(),
            Refusal::WaitTooLong(Cause::Cooldown),
        ),
        (
            Cooldown::None,
            now + 65 * SECOND,
            far(),
            Refusal::WaitTooLong(Cause::RateLimit),
        ),
        (
            Cooldown::Until(now + 10 * SECOND),
            now,
            now + 5 * SECOND,
            Refusal::Deadline(Stage::Cooldown),
        ),
        (
            Cooldown::None,
            now + 14 * SECOND,
            now + 5 * SECOND,
            Refusal::Deadline(Stage::RateLimit),
        ),
        (Cooldown::UntilRestart, now, far(), Refusal::CoolingDown),
    ];
    for (cooldown, tat, deadline, refusal) in cases {
        let state = new_state();
        {
            let mut bucket = state.bucket.lock().unwrap();
            bucket.cooldown = cooldown;
            bucket.tat = tat;
        }
        let before = bucket(&state);
        let result = acquire(&state, &permits, None, deadline).await.map(drop);
        assert_eq!(result, Err(refusal));
        let after = bucket(&state);
        assert_eq!(
            (after.tat, after.granted, after.cooldown),
            (before.tat, 0, before.cooldown)
        );
        assert_eq!(Instant::now(), now, "refused without waiting");
    }

    // Exactly 60 s is allowed.
    let state = new_state();
    state.bucket.lock().unwrap().cooldown = Cooldown::Until(now + 60 * SECOND);
    let task = spawn_acquire(&state, &permits, None, far()).await;
    let granted = task.await.unwrap();
    assert_eq!(granted, Ok(now + 60 * SECOND));
}

#[tokio::test(start_paused = true)]
async fn an_extended_cooldown_cannot_stretch_the_wait_past_60_seconds() {
    let state = new_state();
    let permits = Arc::new(Semaphore::new(1));
    let t0 = Instant::now();
    state
        .bucket
        .lock()
        .unwrap()
        .record_429(t0, Some(40 * SECOND));
    let task = spawn_acquire(&state, &permits, None, far()).await;
    advance(30 * SECOND).await;
    // Recorded at t0 + 30 s: the end moves to t0 + 70 s, 70 s of planned wait in all.
    RateLimiter::on_429(&state, Some(40 * SECOND)).unwrap();
    assert_eq!(
        task.await.unwrap(),
        Err(Refusal::WaitTooLong(Cause::Cooldown))
    );
    assert_eq!(Instant::now(), t0 + 40 * SECOND);
    assert_eq!(bucket(&state).granted, 0);
}

#[tokio::test(start_paused = true)]
async fn the_turn_is_first_in_first_out() {
    let state = new_state();
    let permits = Arc::new(Semaphore::new(16));
    let start = Instant::now();
    for _ in 0..5 {
        drop(acquire(&state, &permits, None, far()).await.unwrap());
    }
    let (sender, mut receiver) = mpsc::unbounded_channel();
    for index in 0..8 {
        let (task_state, permits, sender) =
            (Arc::clone(&state), Arc::clone(&permits), sender.clone());
        // Each request waits before the next one starts (M2). With no backoff, the first
        // thing `acquire` can wait for is the turn: the first request takes it and waits
        // for the rate limit holding it, and every later one waits in the turn's queue.
        spawn_waiting(async move {
            let slot = acquire(&task_state, &permits, None, far()).await.unwrap();
            sender.send((index, Instant::now())).unwrap();
            drop(slot);
        })
        .await;
        assert!(
            state.turn.try_lock().is_err(),
            "the first request holds the turn"
        );
    }
    drop(sender);
    let mut order = Vec::new();
    while let Some(grant) = receiver.recv().await {
        order.push(grant);
    }
    let expected: Vec<_> = (0..8)
        .map(|index| (index, start + (index + 1) * SECOND))
        .collect();
    assert_eq!(order, expected);
}

#[tokio::test(start_paused = true)]
async fn the_turn_is_not_held_in_flight() {
    let state = new_state();
    let permits = Arc::new(Semaphore::new(2));
    let in_flight = acquire(&state, &permits, None, far()).await.unwrap();
    assert!(state.turn.try_lock().is_ok());
    let start = Instant::now();
    let second = acquire(&state, &permits, None, far()).await.unwrap();
    assert_eq!(Instant::now(), start);
    drop((in_flight, second));
}

#[tokio::test(start_paused = true)]
async fn permits_freed_at_once_never_allow_more_than_the_burst() {
    let state = new_state();
    let permits = Arc::new(Semaphore::new(10));
    let blocker = Arc::clone(&permits).acquire_many_owned(10).await.unwrap();
    let start = Instant::now();
    let mut tasks = Vec::new();
    for _ in 0..20 {
        tasks.push(spawn_acquire(&state, &permits, None, far()).await);
    }
    advance(3 * SECOND).await;
    settle().await;
    assert_eq!(bucket(&state).granted, 0);
    let released = Instant::now();
    drop(blocker);
    let mut times = Vec::new();
    for task in tasks {
        times.push(task.await.unwrap().unwrap());
    }
    times.sort();
    assert_eq!(times.iter().filter(|at| **at == released).count(), 5);
    assert!(times[0] >= start + 3 * SECOND);
    assert_within_rate(&times);
    assert_eq!(permits.available_permits(), 10);
}

#[tokio::test(start_paused = true)]
async fn waiting_requests_get_no_grant_before_the_cooldown_ends() {
    // One request waits for a permit and one for the turn behind it.
    let state = new_state();
    let permits = Arc::new(Semaphore::new(1));
    let blocker = Arc::clone(&permits).acquire_owned().await.unwrap();
    let waiting = [
        spawn_acquire(&state, &permits, None, far()).await,
        spawn_acquire(&state, &permits, None, far()).await,
    ];
    let recorded_at = Instant::now();
    RateLimiter::on_429(&state, Some(10 * SECOND)).unwrap();
    drop(blocker);
    for task in waiting {
        assert!(task.await.unwrap().unwrap() >= recorded_at + 10 * SECOND);
    }

    // One request waits for the rate limit and one for the turn behind it.
    let state = new_state();
    let permits = Arc::new(Semaphore::new(4));
    for _ in 0..5 {
        drop(acquire(&state, &permits, None, far()).await.unwrap());
    }
    let waiting = [
        spawn_acquire(&state, &permits, None, far()).await,
        spawn_acquire(&state, &permits, None, far()).await,
    ];
    advance(500 * MILLI).await;
    let recorded_at = Instant::now();
    RateLimiter::on_429(&state, Some(10 * SECOND)).unwrap();
    let mut times = Vec::new();
    for task in waiting {
        times.push(task.await.unwrap().unwrap());
    }
    assert_eq!(
        times,
        [recorded_at + 10 * SECOND, recorded_at + 11 * SECOND]
    );
}

#[tokio::test(start_paused = true)]
async fn a_held_permit_delays_the_send_past_the_cooldown_end() {
    let state = new_state();
    let permits = Arc::new(Semaphore::new(1));
    let recorded_at = Instant::now();
    RateLimiter::on_429(&state, Some(10 * SECOND)).unwrap();
    let blocker = Arc::clone(&permits).acquire_owned().await.unwrap();
    let task = spawn_acquire(&state, &permits, None, far()).await;
    advance(12 * SECOND).await;
    settle().await;
    assert_eq!(bucket(&state).granted, 0);
    drop(blocker);
    assert_eq!(task.await.unwrap(), Ok(recorded_at + 12 * SECOND));
}

#[tokio::test(start_paused = true)]
async fn a_429_without_retry_after_allows_the_next_send_60_seconds_after_receipt() {
    let state = new_state();
    let permits = Arc::new(Semaphore::new(1));
    let received_at = Instant::now();
    RateLimiter::on_429(&state, Some(Limits::PRODUCTION.default_cooldown)).unwrap();
    let retry = retry::next(
        1,
        received_at,
        RetryAfter::Missing,
        far(),
        &Limits::PRODUCTION,
    );
    let Next::Retry(not_before) = retry else {
        panic!("no retry: {retry:?}");
    };
    assert_eq!(not_before, received_at + SECOND);
    let mut waited = WaitBreakdown::default();
    let slot = RateLimiter::acquire(
        &state,
        &permits,
        Some(not_before),
        far(),
        MAX_WAIT,
        &mut waited,
    )
    .await
    .unwrap();
    drop(slot);
    // Waits do not add up: the send is at 60 s, not 61 s.
    assert_eq!(Instant::now(), received_at + 60 * SECOND);
    assert_eq!((waited.backoff, waited.cooldown), (SECOND, 59 * SECOND));
}

#[tokio::test(start_paused = true)]
async fn dropping_a_waiting_acquire_frees_everything() {
    let check = |state: &Arc<ConnState>, permits: &Arc<Semaphore>, free: usize| {
        assert_eq!(Arc::strong_count(state), 1);
        assert!(state.turn.try_lock().is_ok());
        assert_eq!(permits.available_permits(), free);
    };

    // Waiting for the retry backoff.
    let (state, permits) = (new_state(), Arc::new(Semaphore::new(1)));
    let task = spawn_acquire(&state, &permits, Some(Instant::now() + 10 * SECOND), far()).await;
    advance(SECOND).await;
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
    check(&state, &permits, 1);

    // Waiting for the turn.
    let (state, permits) = (new_state(), Arc::new(Semaphore::new(1)));
    let turn = state.turn.lock().await;
    let task = spawn_acquire(&state, &permits, None, far()).await;
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
    drop(turn);
    check(&state, &permits, 1);

    // Waiting for the rate limit.
    let (state, permits) = (new_state(), Arc::new(Semaphore::new(1)));
    for _ in 0..5 {
        drop(acquire(&state, &permits, None, far()).await.unwrap());
    }
    let task = spawn_acquire(&state, &permits, None, far()).await;
    advance(500 * MILLI).await;
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
    check(&state, &permits, 1);

    // Waiting for a permit.
    let (state, permits) = (new_state(), Arc::new(Semaphore::new(1)));
    let blocker = Arc::clone(&permits).acquire_owned().await.unwrap();
    let task = spawn_acquire(&state, &permits, None, far()).await;
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
    check(&state, &permits, 0);
    drop(blocker);
    check(&state, &permits, 1);
    // The spent tokens stay spent: none were spent here.
    assert_eq!(bucket(&state).granted, 0);

    // A granted slot returns its permit when it drops.
    let slot = acquire(&state, &permits, None, far()).await.unwrap();
    assert_eq!(permits.available_permits(), 0);
    drop(slot);
    check(&state, &permits, 1);
    assert_eq!(bucket(&state).granted, 1);
}

fn table() -> Table {
    Table {
        states: HashMap::new(),
        sweep_threshold: INITIAL_SWEEP_THRESHOLD,
        next_full_sweep: None,
        sweeps: 0,
    }
}

#[tokio::test(start_paused = true)]
async fn only_states_like_new_ones_are_reclaimed() {
    let now = Instant::now();
    let mut table = table();
    let mut keep = HashSet::new();
    let mut held = Vec::new();
    let mut add = |table: &mut Table, reclaimable: bool, set: &dyn Fn(&mut Bucket)| {
        let id = ConnectionId::generate();
        let state = Arc::new(ConnState::new(now));
        set(&mut state.bucket.lock().unwrap());
        table.states.insert(id, Arc::clone(&state));
        if !reclaimable {
            keep.insert(id);
        }
        state
    };
    add(&mut table, true, &|_| {});
    add(&mut table, true, &|bucket| {
        bucket.cooldown = Cooldown::Until(now)
    });
    held.push(add(&mut table, false, &|_| {}));
    add(&mut table, false, &|bucket| {
        bucket.tat = now + Duration::from_nanos(1)
    });
    add(&mut table, false, &|bucket| {
        bucket.cooldown = Cooldown::Until(now + SECOND)
    });
    add(&mut table, false, &|bucket| {
        bucket.cooldown = Cooldown::UntilRestart
    });
    let poisoned = add(&mut table, false, &|_| {});
    let clone = Arc::clone(&poisoned);
    thread::spawn(move || {
        let _guard = clone.bucket.lock().unwrap();
        panic!("poisons the bucket on purpose");
    })
    .join()
    .unwrap_err();
    drop(poisoned);

    table.sweep(now);
    let left: HashSet<_> = table.states.keys().copied().collect();
    assert_eq!(left, keep);
}

#[tokio::test(start_paused = true)]
async fn a_reclaimed_state_grants_at_the_same_times() {
    let limiter = RateLimiter::new(16);
    let id = ConnectionId::generate();
    let t0 = Instant::now();
    {
        let state = limiter.state(id).unwrap();
        let mut bucket = state.bucket.lock().unwrap();
        for _ in 0..3 {
            assert_eq!(bucket.try_consume(t0, far()), Decision::Granted);
        }
    }
    advance(3 * SECOND).await;
    let now = Instant::now();
    let mut old = bucket(&limiter.state(id).unwrap());
    limiter.table.lock().unwrap().sweep(now);
    assert_eq!(limiter.len(), 0);
    let fresh = limiter.state(id).unwrap();
    let mut new = bucket(&fresh);
    for step in 0..12 {
        let at = now + step * 300 * MILLI;
        assert_eq!(old.ready_at(at), new.ready_at(at), "step {step}");
        assert_eq!(
            old.try_consume(at, far()),
            new.try_consume(at, far()),
            "step {step}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn at_the_cap_new_keys_fail_and_existing_states_stay() {
    let limiter = RateLimiter::new(2);
    let (a, b) = (ConnectionId::generate(), ConnectionId::generate());
    let held_a = limiter.state(a).unwrap();
    RateLimiter::on_429(&held_a, Some(30 * SECOND)).unwrap();
    let held_b = limiter.state(b).unwrap();
    assert_eq!(
        limiter.state(ConnectionId::generate()).err(),
        Some(TransportErrorKind::RateStateExhausted)
    );
    assert!(Arc::ptr_eq(&limiter.state(a).unwrap(), &held_a));
    assert!(Arc::ptr_eq(&limiter.state(b).unwrap(), &held_b));
    assert!(matches!(bucket(&held_a).cooldown, Cooldown::Until(_)));
}

#[tokio::test(start_paused = true)]
async fn at_the_cap_a_fruitless_sweep_is_not_repeated_within_a_second() {
    let limiter = RateLimiter::new(2);
    let (a, b) = (ConnectionId::generate(), ConnectionId::generate());
    let held_a = limiter.state(a).unwrap();
    let held_b = limiter.state(b).unwrap();
    let exhausted = Some(TransportErrorKind::RateStateExhausted);

    assert_eq!(limiter.state(ConnectionId::generate()).err(), exhausted);
    assert_eq!(limiter.sweeps(), 1);
    advance(500 * MILLI).await;
    assert_eq!(limiter.state(ConnectionId::generate()).err(), exhausted);
    assert_eq!(limiter.sweeps(), 1, "rejected without a sweep");

    // `a` becomes reclaimable, but within the second new keys are still rejected at once,
    // while existing keys are served as usual.
    drop(held_a);
    advance(499 * MILLI).await;
    assert_eq!(limiter.state(ConnectionId::generate()).err(), exhausted);
    assert!(Arc::ptr_eq(&limiter.state(b).unwrap(), &held_b));
    assert_eq!(limiter.sweeps(), 1);

    advance(MILLI).await;
    let c = ConnectionId::generate();
    assert!(limiter.state(c).is_ok());
    assert_eq!(limiter.sweeps(), 2);
    assert_eq!(limiter.len(), 2);
    assert!(limiter.granted(a).is_none());
}

#[tokio::test(start_paused = true)]
async fn below_the_cap_the_sweep_threshold_doubles() {
    let limiter = RateLimiter::new(1000);
    let held: Vec<_> = (0..64)
        .map(|_| limiter.state(ConnectionId::generate()).unwrap())
        .collect();
    assert_eq!(limiter.sweeps(), 0);
    let mut more = vec![limiter.state(ConnectionId::generate()).unwrap()];
    assert_eq!(limiter.sweeps(), 1);
    for _ in 65..128 {
        more.push(limiter.state(ConnectionId::generate()).unwrap());
    }
    assert_eq!(limiter.sweeps(), 1);
    more.push(limiter.state(ConnectionId::generate()).unwrap());
    assert_eq!(limiter.sweeps(), 2);
    drop((held, more));
}

/// Threads race new keys, which keep sweeping a small table, against lookups of a state in
/// use and of one cooling down. The state in use is never split into two, and the cooldown
/// is never lost.
#[test]
fn reclamation_races_never_split_or_drop_a_needed_state() {
    let limiter = RateLimiter::new(8);
    let busy = ConnectionId::generate();
    let held = limiter.state(busy).unwrap();
    let cooling = ConnectionId::generate();
    RateLimiter::on_429(&limiter.state(cooling).unwrap(), Some(3600 * SECOND)).unwrap();
    let barrier = Barrier::new(4);
    thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                barrier.wait();
                for _ in 0..2000 {
                    match limiter.state(ConnectionId::generate()) {
                        Ok(_) | Err(TransportErrorKind::RateStateExhausted) => {}
                        Err(other) => panic!("{other:?}"),
                    }
                    assert!(Arc::ptr_eq(&limiter.state(busy).unwrap(), &held));
                    let state = limiter.state(cooling).unwrap();
                    assert!(matches!(bucket(&state).cooldown, Cooldown::Until(_)));
                }
            });
        }
    });
    assert!(limiter.sweeps() > 0);
    assert!(limiter.len() <= 8);
}
