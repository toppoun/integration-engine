//! The absolute deadline of one attempt, and running a future against it (spec 3.4).
//!
//! An attempt's deadline is fixed once, as an instant, when its send is granted, and every
//! wait of the attempt is measured against that instant. reqwest's own timeout is relative
//! and starts only inside `send`, after reqwest has converted the URL and assembled the
//! request, so it can end late but never early; IE's deadline does not depend on it.
//!
//! Three questions are kept apart (R2): whether to start or go on polling (`before` checks
//! the clock before every poll), what to do with a result already obtained (`Timed::Late`
//! hands it to the caller to record), and whether a result may be a success (only
//! `Timed::InTime`). A check and the call after it are not atomic: the thread can be
//! descheduled in between, so a poll can start after the deadline. Its result is then seen
//! as late.

use std::{
    future::{Future, poll_fn},
    pin::pin,
    task::Poll,
    time::Duration,
};

use tokio::time::{Instant, sleep_until};

/// The deadline of an attempt granted at `now`: the earlier of `now + max` and the fetch's
/// deadline. `None` when the fetch's deadline has passed: nothing may be sent.
pub(super) fn attempt_deadline(now: Instant, deadline: Instant, max: Duration) -> Option<Instant> {
    if now >= deadline {
        return None;
    }
    Some(
        now.checked_add(max)
            .map_or(deadline, |end| end.min(deadline)),
    )
}

/// How a future ended against a deadline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Timed<T> {
    /// Completed, and the deadline had not passed when that was seen.
    InTime(T),
    /// Completed, but the deadline had passed when that was seen. The output was obtained
    /// and may be recorded; it is never a success.
    Late(T),
    /// The deadline passed first. Nothing was obtained.
    Expired,
}

/// Runs `future` until `deadline`. Unlike `tokio::time::timeout_at`, which polls the inner
/// future first and returns its output as in time even when the deadline has passed, this
/// checks the clock before every poll of the inner future, and does not poll it once the
/// deadline is reached; and it checks again when the inner future completes, marking an
/// output seen at or after the deadline as late instead of dropping it. Its own timer ends
/// the wait even if the inner future never wakes it.
///
/// It cannot interrupt the inner future while that future runs synchronously in a poll, nor
/// stop the thread being descheduled between a check and the poll after it.
pub(super) async fn before<F: Future>(deadline: Instant, future: F) -> Timed<F::Output> {
    let mut future = pin!(future);
    let mut timer = pin!(sleep_until(deadline));
    poll_fn(|cx| {
        if Instant::now() >= deadline {
            return Poll::Ready(Timed::Expired);
        }
        if let Poll::Ready(output) = future.as_mut().poll(cx) {
            #[cfg(test)]
            late::cross(deadline);
            return Poll::Ready(if Instant::now() >= deadline {
                Timed::Late(output)
            } else {
                Timed::InTime(output)
            });
        }
        timer.as_mut().poll(cx).map(|()| Timed::Expired)
    })
    .await
}

/// A test seam: makes the next completion seen by `before` on this thread cross its
/// deadline, as if the thread had been descheduled between the inner future's completion
/// and the check after it. Per thread, so tests running in parallel do not see it; each
/// `#[tokio::test]` runs its fetches on its own thread.
#[cfg(test)]
pub(super) mod late {
    use std::cell::Cell;

    use tokio::time::Instant;

    thread_local! {
        static NEXT: Cell<bool> = const { Cell::new(false) };
    }

    /// The next future that completes in `before` on this thread is seen as late.
    pub(in crate::transport) fn arm() {
        NEXT.with(|next| next.set(true));
    }

    /// Whether a completion is still to be made late on this thread.
    pub(in crate::transport) fn armed() -> bool {
        NEXT.with(Cell::get)
    }

    /// Blocks the thread until just past `deadline`, once, if armed.
    pub(super) fn cross(deadline: Instant) {
        if NEXT.with(|next| next.replace(false)) {
            let left = deadline.saturating_duration_since(Instant::now());
            std::thread::sleep(left + std::time::Duration::from_millis(1));
        }
    }
}

#[cfg(test)]
mod tests;
