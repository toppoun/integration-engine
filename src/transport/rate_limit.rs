//! The rate limit, 429 cooldown and send order of each Connection, and the grant of a send
//! (spec 3.7, 3.8).
//!
//! When both synchronous mutexes are needed, lock the table before the bucket. Neither
//! mutex is held across an `await`. The asynchronous `turn` mutex stays locked while the
//! request waits for a send grant, including waits for the rate limit, cooldown and permit.
//! Code inside a bucket's lock does not index, unwrap or overflow, so it cannot panic and
//! poison the lock.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use tokio::{
    sync::{OwnedSemaphorePermit, Semaphore},
    time::{Instant, sleep_until, timeout_at},
};
use tracing::debug;

use super::{Stage, StopReason, TransportErrorKind, WaitBreakdown};
use crate::domain::ConnectionId;

/// GCRA emission interval `T`: one token a second.
const EMISSION_INTERVAL: Duration = Duration::from_secs(1);
/// GCRA tolerance `τ = (5 − 1) × T`: a burst of 5.
const BURST_TOLERANCE: Duration = Duration::from_secs(4);
const INITIAL_SWEEP_THRESHOLD: usize = 64;
/// At the cap, a sweep that freed nothing is not repeated sooner than this (F-4).
const FULL_SWEEP_INTERVAL: Duration = Duration::from_secs(1);

pub(super) struct RateLimiter {
    table: Mutex<Table>,
    max_states: usize,
}

struct Table {
    states: HashMap<ConnectionId, Arc<ConnState>>,
    /// A new key sweeps the table when it holds this many states (or the cap).
    sweep_threshold: usize,
    /// At the cap, the earliest time of the next sweep.
    next_full_sweep: Option<Instant>,
    #[cfg(test)]
    sweeps: u64,
}

pub(super) struct ConnState {
    /// The send order of the Connection's requests (FIFO).
    turn: tokio::sync::Mutex<()>,
    bucket: Mutex<Bucket>,
}

#[derive(Clone, Copy, Debug)]
struct Bucket {
    /// GCRA theoretical arrival time of the next token.
    tat: Instant,
    cooldown: Cooldown,
    #[cfg(test)]
    granted: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cooldown {
    None,
    Until(Instant),
    UntilRestart,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ready {
    At(Instant, Cause),
    Never,
}

/// What the wait until a send is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cause {
    RateLimit,
    Cooldown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Decision {
    Granted,
    NotYet,
    Expired,
    Refused,
}

/// A granted send: the token is spent and the permit held until it drops.
pub(super) struct SendSlot {
    _permit: OwnedSemaphorePermit,
}

/// Why no send was granted. No token was spent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Refusal {
    Deadline(Stage),
    WaitTooLong(Cause),
    /// Cooling down until restart.
    CoolingDown,
    Internal,
}

impl Refusal {
    /// The error when this refused the first attempt.
    pub(super) fn first_attempt_error(self) -> TransportErrorKind {
        match self {
            Self::Deadline(Stage::RateLimit) | Self::WaitTooLong(Cause::RateLimit) => {
                TransportErrorKind::RateLimitWaitExceeded
            }
            Self::Deadline(Stage::Cooldown)
            | Self::WaitTooLong(Cause::Cooldown)
            | Self::CoolingDown => TransportErrorKind::CoolingDown,
            Self::Deadline(_) => TransportErrorKind::DeadlineExceeded,
            Self::Internal => TransportErrorKind::Internal,
        }
    }

    pub(super) fn stop_reason(self) -> Option<StopReason> {
        match self {
            Self::Deadline(stage) => Some(StopReason::DeadlineExceeded(stage)),
            Self::WaitTooLong(Cause::RateLimit) => Some(StopReason::RateLimitWaitExceeded),
            Self::WaitTooLong(Cause::Cooldown) | Self::CoolingDown => Some(StopReason::CoolingDown),
            Self::Internal => None,
        }
    }
}

impl Cause {
    fn stage(self) -> Stage {
        match self {
            Self::RateLimit => Stage::RateLimit,
            Self::Cooldown => Stage::Cooldown,
        }
    }
}

impl RateLimiter {
    pub(super) fn new(max_states: usize) -> Self {
        Self {
            table: Mutex::new(Table {
                states: HashMap::new(),
                sweep_threshold: INITIAL_SWEEP_THRESHOLD,
                next_full_sweep: None,
                #[cfg(test)]
                sweeps: 0,
            }),
            max_states,
        }
    }

    /// The Connection's state, made if it has none. Fails with `RateStateExhausted` when the
    /// table is full of states that cannot be reclaimed safely; no state is ever evicted.
    pub(super) fn state(
        &self,
        connection: ConnectionId,
    ) -> Result<Arc<ConnState>, TransportErrorKind> {
        let mut table = self
            .table
            .lock()
            .map_err(|_| TransportErrorKind::Internal)?;
        // Taken after the lock: an earlier time could only make fewer states reclaimable.
        let now = Instant::now();
        if let Some(state) = table.states.get(&connection) {
            return Ok(Arc::clone(state));
        }
        let before = table.states.len();
        let mut swept = None;
        if before >= table.sweep_threshold.min(self.max_states) {
            let full = before >= self.max_states;
            if full && table.next_full_sweep.is_some_and(|at| now < at) {
                return Err(TransportErrorKind::RateStateExhausted);
            }
            table.sweep(now);
            let after = table.states.len();
            table.sweep_threshold = INITIAL_SWEEP_THRESHOLD.max(after.saturating_mul(2));
            swept = Some((before, after));
            if after >= self.max_states {
                table.next_full_sweep = now.checked_add(FULL_SWEEP_INTERVAL);
                drop(table);
                debug!(
                    states_before = before,
                    states_after = after,
                    "swept rate limit states"
                );
                return Err(TransportErrorKind::RateStateExhausted);
            }
            table.next_full_sweep = None;
        }
        let state = Arc::new(ConnState::new(now));
        table.states.insert(connection, Arc::clone(&state));
        drop(table);
        if let Some((before, after)) = swept {
            debug!(
                states_before = before,
                states_after = after,
                "swept rate limit states"
            );
        }
        Ok(state)
    }

    /// Waits for and grants one send (spec 3.7.3): the backoff, the Connection's turn, the
    /// rate limit and cooldown, a permit, then the final check that spends the token.
    /// While it waits for the rate limit or cooldown it holds no permit; it holds the turn
    /// until the grant. Every wait ends by `deadline`.
    pub(super) async fn acquire(
        state: &ConnState,
        permits: &Arc<Semaphore>,
        not_before: Option<Instant>,
        deadline: Instant,
        max_wait: Duration,
        waited: &mut WaitBreakdown,
    ) -> Result<SendSlot, Refusal> {
        if let Some(not_before) = not_before {
            if not_before >= deadline {
                return Err(Refusal::Deadline(Stage::Backoff));
            }
            let start = Instant::now();
            sleep_until(not_before).await;
            waited.backoff += start.elapsed();
        }

        let start = Instant::now();
        let turn = timeout_at(deadline, state.turn.lock()).await;
        waited.turn += start.elapsed();
        let turn = turn.map_err(|_| Refusal::Deadline(Stage::Turn))?;

        // The rate limit and cooldown wait planned for this attempt. Only ever grows, so a
        // cooldown extended during the wait cannot push the total past `max_wait`.
        let mut planned = Duration::ZERO;
        loop {
            let (ready, now) = {
                let bucket = state.lock_bucket()?;
                let now = Instant::now();
                (bucket.ready_at(now), now)
            };
            let Ready::At(at, cause) = ready else {
                return Err(Refusal::CoolingDown);
            };
            if at > now {
                // `now` may be older than the true time, which only makes the wait look
                // shorter than it is: the limit is never missed because of it.
                planned = planned.saturating_add(at.duration_since(now));
                if planned > max_wait {
                    return Err(Refusal::WaitTooLong(cause));
                }
                if at >= deadline {
                    return Err(Refusal::Deadline(cause.stage()));
                }
                sleep_until(at).await;
                let slept = now.elapsed();
                match cause {
                    Cause::RateLimit => waited.rate_limit += slept,
                    Cause::Cooldown => waited.cooldown += slept,
                }
            }

            let start = Instant::now();
            let permit = timeout_at(deadline, Arc::clone(permits).acquire_owned()).await;
            waited.permit += start.elapsed();
            let permit = permit
                .map_err(|_| Refusal::Deadline(Stage::Permit))?
                .map_err(|_| Refusal::Internal)?;

            let decision = {
                let mut bucket = state.lock_bucket()?;
                // Taken after the lock, so the check and the spend use the same time.
                let now = Instant::now();
                bucket.try_consume(now, deadline)
            };
            match decision {
                Decision::Granted => {
                    // Not held while the request is in flight.
                    drop(turn);
                    return Ok(SendSlot { _permit: permit });
                }
                // A cooldown began while this waited for the permit: give the permit back
                // and wait again.
                Decision::NotYet => drop(permit),
                Decision::Expired => return Err(Refusal::Deadline(Stage::BeforeSend)),
                Decision::Refused => return Err(Refusal::CoolingDown),
            }
        }
    }

    /// Records a 429's cooldown on the Connection, from the time taken after the lock.
    /// `wait` is `None` for one that lasts until restart. Returns `false` when `wait` could
    /// not be represented from the recording time, which then stops the Connection until
    /// restart: the caller reports the `Retry-After` as unrepresentable. Nothing in the
    /// critical section logs, awaits or can panic.
    pub(super) fn on_429(
        state: &ConnState,
        wait: Option<Duration>,
    ) -> Result<bool, TransportErrorKind> {
        let mut bucket = state
            .bucket
            .lock()
            .map_err(|_| TransportErrorKind::Internal)?;
        let recorded_at = Instant::now();
        Ok(bucket.record_429(recorded_at, wait))
    }
}

impl Table {
    /// Removes the states that behave exactly like a new one and that nothing else holds.
    fn sweep(&mut self, now: Instant) {
        #[cfg(test)]
        {
            self.sweeps += 1;
        }
        self.states
            .retain(|_, state| Arc::strong_count(state) > 1 || !state.reclaimable(now));
    }
}

impl ConnState {
    fn new(now: Instant) -> Self {
        Self {
            turn: tokio::sync::Mutex::new(()),
            bucket: Mutex::new(Bucket::new(now)),
        }
    }

    fn lock_bucket(&self) -> Result<MutexGuard<'_, Bucket>, Refusal> {
        self.bucket.lock().map_err(|_| Refusal::Internal)
    }

    /// A poisoned bucket is never reclaimed.
    fn reclaimable(&self, now: Instant) -> bool {
        self.bucket
            .lock()
            .is_ok_and(|bucket| bucket.reclaimable(now))
    }
}

impl Bucket {
    /// A full bucket without a cooldown, as for a Connection never seen before.
    fn new(now: Instant) -> Self {
        Self {
            tat: now,
            cooldown: Cooldown::None,
            #[cfg(test)]
            granted: 0,
        }
    }

    /// The earliest time a send could be granted, without changing the state:
    /// `max(now, max(tat, now) − τ, end of cooldown)`.
    fn ready_at(&self, now: Instant) -> Ready {
        let rate_at = self
            .tat
            .max(now)
            .checked_sub(BURST_TOLERANCE)
            .map_or(now, |at| at.max(now));
        match self.cooldown {
            Cooldown::UntilRestart => Ready::Never,
            Cooldown::Until(end) if end > now && end >= rate_at => Ready::At(end, Cause::Cooldown),
            Cooldown::None | Cooldown::Until(_) => Ready::At(rate_at, Cause::RateLimit),
        }
    }

    /// The final check and the spend, in one critical section with one `now`.
    fn try_consume(&mut self, now: Instant, deadline: Instant) -> Decision {
        if now >= deadline {
            return Decision::Expired;
        }
        match self.ready_at(now) {
            Ready::Never => Decision::Refused,
            Ready::At(at, _) if at > now => Decision::NotYet,
            Ready::At(..) => match self.tat.max(now).checked_add(EMISSION_INTERVAL) {
                Some(next) => {
                    self.tat = next;
                    #[cfg(test)]
                    {
                        self.granted += 1;
                    }
                    Decision::Granted
                }
                None => {
                    self.cooldown = Cooldown::UntilRestart;
                    Decision::Refused
                }
            },
        }
    }

    /// Never shortens what is recorded: the later cooldown and the later `tat` win. The
    /// Connection resumes with at most one token at the end (`tat ≥ end + τ`). Returns
    /// `false` when `wait` was given but its end, or the end plus τ, cannot be represented;
    /// the Connection then cools down until restart.
    fn record_429(&mut self, recorded_at: Instant, wait: Option<Duration>) -> bool {
        let Some(wait) = wait else {
            self.cooldown = Cooldown::UntilRestart;
            return true;
        };
        let until = recorded_at
            .checked_add(wait)
            .and_then(|end| Some((end, end.checked_add(BURST_TOLERANCE)?)));
        match until {
            Some((end, tat)) => {
                self.cooldown = later(self.cooldown, Cooldown::Until(end));
                self.tat = self.tat.max(tat);
                true
            }
            None => {
                self.cooldown = Cooldown::UntilRestart;
                false
            }
        }
    }

    fn reclaimable(&self, now: Instant) -> bool {
        self.tat <= now
            && match self.cooldown {
                Cooldown::None => true,
                Cooldown::Until(end) => end <= now,
                Cooldown::UntilRestart => false,
            }
    }
}

fn later(a: Cooldown, b: Cooldown) -> Cooldown {
    match (a, b) {
        (Cooldown::UntilRestart, _) | (_, Cooldown::UntilRestart) => Cooldown::UntilRestart,
        (Cooldown::None, other) | (other, Cooldown::None) => other,
        (Cooldown::Until(a), Cooldown::Until(b)) => Cooldown::Until(a.max(b)),
    }
}

#[cfg(test)]
impl RateLimiter {
    pub(super) fn len(&self) -> usize {
        self.table.lock().unwrap().states.len()
    }

    pub(super) fn sweeps(&self) -> u64 {
        self.table.lock().unwrap().sweeps
    }

    /// The number of sends granted to the Connection and its `tat`, if it has a state.
    pub(super) fn granted(&self, connection: ConnectionId) -> Option<(u64, Instant)> {
        let table = self.table.lock().unwrap();
        let bucket = *table.states.get(&connection)?.bucket.lock().unwrap();
        Some((bucket.granted, bucket.tat))
    }

    /// Whether nothing holds the Connection's state or its turn: no fetch of it is in
    /// progress, and the state could be reclaimed once its tokens refill.
    pub(super) fn idle(&self, connection: ConnectionId) -> Option<bool> {
        let table = self.table.lock().unwrap();
        let state = table.states.get(&connection)?;
        Some(Arc::strong_count(state) == 1 && state.turn.try_lock().is_ok())
    }

    /// Whether a cooldown is recorded for the Connection. `false` also when either lock is
    /// held: a caller that logs is never inside the limiter's critical section.
    pub(super) fn cooling_down(&self, connection: ConnectionId) -> bool {
        let Ok(table) = self.table.try_lock() else {
            return false;
        };
        let Some(state) = table.states.get(&connection) else {
            return false;
        };
        state
            .bucket
            .try_lock()
            .is_ok_and(|bucket| bucket.cooldown != Cooldown::None)
    }
}

#[cfg(test)]
mod tests;
