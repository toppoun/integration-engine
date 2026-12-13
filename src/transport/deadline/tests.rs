use std::{
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    thread,
};

use tokio::time::timeout_at;

use super::*;

const MILLI: Duration = Duration::from_millis(1);
const SECOND: Duration = Duration::from_secs(1);

/// A future that, on its first poll, blocks the thread for `block` and then completes:
/// synchronous work inside a poll, such as a slow URL conversion or a blocking resolver.
fn ready_after_blocking(block: Duration) -> impl Future<Output = u32> {
    poll_fn(move |_| {
        thread::sleep(block);
        Poll::Ready(7)
    })
}

#[test]
fn the_attempt_deadline_is_the_earlier_of_30_seconds_and_the_fetch_deadline() {
    let now = Instant::now();
    let max = 30 * SECOND;
    assert_eq!(
        attempt_deadline(now, now + 60 * SECOND, max),
        Some(now + max)
    );
    assert_eq!(attempt_deadline(now, now + max, max), Some(now + max));
    assert_eq!(
        attempt_deadline(now, now + 10 * SECOND, max),
        Some(now + 10 * SECOND)
    );
    let nano = Duration::from_nanos(1);
    assert_eq!(attempt_deadline(now, now + nano, max), Some(now + nano));
    // No time left at the grant: nothing is sent (F-2).
    assert_eq!(attempt_deadline(now, now, max), None);
    assert_eq!(attempt_deadline(now + SECOND, now, max), None);
    // `now + max` past the end of time: the fetch's deadline still bounds the attempt.
    assert_eq!(
        attempt_deadline(now, now + SECOND, Duration::MAX),
        Some(now + SECOND)
    );
}

/// The library fact behind `before` (H1): `timeout_at` polls the inner future first, so a
/// result that only becomes ready after the deadline is returned as if in time.
#[tokio::test]
async fn timeout_at_returns_a_result_that_arrives_after_the_deadline() {
    let deadline = Instant::now() + 20 * MILLI;
    let result = timeout_at(deadline, ready_after_blocking(60 * MILLI)).await;
    assert_eq!(result, Ok(7));
    assert!(Instant::now() >= deadline);
}

/// R2: a result obtained after the deadline is kept, for the caller to record, and marked
/// late, so it is never taken for one in time.
#[tokio::test]
async fn before_keeps_a_result_that_arrives_after_the_deadline_as_late() {
    let deadline = Instant::now() + 20 * MILLI;
    let result = before(deadline, ready_after_blocking(60 * MILLI)).await;
    assert_eq!(result, Timed::Late(7));
}

#[tokio::test]
async fn before_does_not_poll_a_future_whose_deadline_has_passed() {
    let polled = AtomicBool::new(false);
    let future = poll_fn(|_| {
        polled.store(true, Ordering::SeqCst);
        Poll::Ready(7)
    });
    let deadline = Instant::now();
    assert_eq!(before(deadline, future).await, Timed::Expired);
    assert!(!polled.load(Ordering::SeqCst));
}

#[tokio::test(start_paused = true)]
async fn before_ends_exactly_at_the_deadline() {
    let start = Instant::now();
    let deadline = start + 300 * MILLI;
    let result = before(deadline, std::future::pending::<()>()).await;
    assert_eq!(result, Timed::Expired);
    assert_eq!(Instant::now(), deadline);
}

/// R2: an inner future that returns `Pending` without ever waking its task cannot hold
/// the wait past the deadline: `before`'s own timer ends it, and the inner future is not
/// polled again once the deadline has passed.
#[tokio::test(start_paused = true)]
async fn the_timer_ends_a_future_that_never_wakes() {
    let polls = AtomicUsize::new(0);
    let silent = poll_fn(|_| {
        polls.fetch_add(1, Ordering::SeqCst);
        Poll::<()>::Pending
    });
    let deadline = Instant::now() + SECOND;
    assert_eq!(before(deadline, silent).await, Timed::Expired);
    assert_eq!(Instant::now(), deadline);
    assert_eq!(polls.load(Ordering::SeqCst), 1);
}

#[tokio::test(start_paused = true)]
async fn before_returns_a_result_that_arrives_in_time() {
    let start = Instant::now();
    let result = before(start + SECOND, async {
        tokio::time::sleep(999 * MILLI).await;
        7
    })
    .await;
    assert_eq!(result, Timed::InTime(7));
    // Exactly at the deadline is too late, and the timer wins: nothing is obtained.
    let result = before(Instant::now() + SECOND, async {
        tokio::time::sleep(SECOND).await;
        7
    })
    .await;
    assert_eq!(result, Timed::Expired);
}

/// The seam the transport tests use to make a completion late: once, on this thread only.
#[tokio::test]
async fn the_late_seam_crosses_the_deadline_once() {
    late::arm();
    let deadline = Instant::now() + 50 * MILLI;
    assert_eq!(before(deadline, async { 7 }).await, Timed::Late(7));
    assert!(Instant::now() > deadline);
    assert!(!late::armed());
    let deadline = Instant::now() + 50 * MILLI;
    assert_eq!(before(deadline, async { 7 }).await, Timed::InTime(7));
    // Not seen by another thread.
    late::arm();
    assert!(!thread::spawn(late::armed).join().unwrap());
    late::cross(Instant::now());
    assert!(!late::armed());
}
