//! What a sent COMMIT did to the database, as PostgreSQL reports it on the same session.
//!
//! Neither the answer to `COMMIT` nor SQLx's result for it settles whether the transaction was
//! applied:
//!
//! - An error does not prove that nothing was applied. In PostgreSQL 18, `CommitTransaction`
//!   (xact.c) treats an error raised after `RecordTransactionCommit` as "too late to abort": the
//!   backend sends the `ERROR` to the client first (`EmitErrorReport` in postgres.c), and the
//!   abort that follows raises `PANIC` because the transaction is already committed. A session
//!   can also end after a local commit, for example when a backend waiting for synchronous
//!   replication is terminated.
//! - Success does not prove that the transaction was applied. SQLx 0.9.1's
//!   `Transaction::commit` returns `Ok` for any `CommandComplete`, also when PostgreSQL ends an
//!   aborted transaction and answers `COMMIT` with the tag `ROLLBACK`.
//!
//! IE reads the transaction ID before COMMIT and, after COMMIT, asks PostgreSQL once on the
//! same session what became of it (`pg_xact_status`). Only `committed` and `aborted` are final.
//! Any other answer, a failed or late query, or a failure that ended the session (`FATAL`,
//! `PANIC`, I/O) leaves the outcome unknown. IE never reconnects, retries or polls to learn
//! more. `pg_current_xact_id` and `pg_xact_status` are executable by every role unless an
//! administrator revokes them; a refused query leaves the outcome unknown.
//!
//! Why the same session can be asked, with SQLx 0.9.1: `Transaction::commit` sends `COMMIT` as
//! a simple query. When it fails with an `ErrorResponse`, SQLx leaves the `ReadyForQuery` that
//! follows unread, and the consumed transaction's `Drop` queues a `ROLLBACK`. The next statement
//! first sends that `ROLLBACK` and reads every pending `ReadyForQuery` (`wait_until_ready`). A
//! `COMMIT` that fails with an `ERROR` has already returned the session to the idle state, so
//! the `ROLLBACK` only draws a warning and the status query runs outside any transaction. If the
//! session died after the `ERROR`, as in the `PANIC` case above, the status query fails.

use sqlx::PgConnection;
use tokio::time::{Instant, timeout_at};

use super::session_continues;

/// The ID of the transaction about to be committed, in PostgreSQL's text form of `xid8`.
/// SQLx 0.9.1 has no `xid8` type, so the ID travels as text and PostgreSQL parses it back.
#[derive(Debug)]
pub(crate) struct TransactionId(String);

impl TransactionId {
    /// Reads the ID of the current transaction. PostgreSQL assigns one if the transaction has
    /// none yet.
    pub(crate) async fn current(conn: &mut PgConnection) -> Result<Self, sqlx::Error> {
        sqlx::query_scalar("SELECT pg_current_xact_id()::text")
            .fetch_one(conn)
            .await
            .map(Self)
    }
}

/// What a sent COMMIT did.
#[derive(Debug)]
pub(crate) enum CommitOutcome {
    /// COMMIT succeeded and PostgreSQL reports the transaction as committed.
    Committed,
    /// COMMIT returned this error, but PostgreSQL reports the transaction as committed.
    AppliedWithError(sqlx::Error),
    /// PostgreSQL reports the transaction as aborted. Holds COMMIT's error, if it returned one.
    NotApplied(Option<sqlx::Error>),
    /// Nothing final is known. The session must not be used again.
    Unknown(Unconfirmed),
}

/// Why the outcome of a COMMIT is unknown.
#[derive(Debug)]
pub(crate) enum Unconfirmed {
    /// COMMIT returned this error, and no final status was obtained.
    Commit(sqlx::Error),
    /// COMMIT succeeded, but the status query failed.
    Status(sqlx::Error),
    /// COMMIT succeeded, but the status query did not finish by the deadline.
    StatusTimedOut,
    /// COMMIT succeeded, but PostgreSQL reported neither `committed` nor `aborted`.
    NotFinal,
}

/// Decides what a sent COMMIT did. `result` is what SQLx returned for COMMIT on `conn`, the
/// connection the transaction ran on. PostgreSQL is asked at most once, and not at all when
/// COMMIT failed in a way that ended the session. The status query must finish by `deadline`;
/// a later answer leaves the outcome unknown and the session in an unknown state.
pub(crate) async fn commit_outcome(
    conn: &mut PgConnection,
    xid: &TransactionId,
    result: Result<(), sqlx::Error>,
    deadline: Instant,
) -> CommitOutcome {
    if let Err(error) = result {
        if !session_continues(&error) {
            // The session ended or the connection broke: there is nobody left to ask.
            return CommitOutcome::Unknown(Unconfirmed::Commit(error));
        }
        return decide(Err(error), status(conn, xid, deadline).await);
    }
    decide(Ok(()), status(conn, xid, deadline).await)
}

/// Asks PostgreSQL once for the status of `xid`.
async fn status(
    conn: &mut PgConnection,
    xid: &TransactionId,
    deadline: Instant,
) -> Result<Option<String>, Unconfirmed> {
    let query = sqlx::query_scalar("SELECT pg_xact_status($1::xid8)")
        .bind(xid.0.as_str())
        .fetch_one(conn);
    match timeout_at(deadline, query).await {
        Ok(Ok(status)) => Ok(status),
        Ok(Err(error)) => Err(Unconfirmed::Status(error)),
        Err(_) => Err(Unconfirmed::StatusTimedOut),
    }
}

/// The decision table. `status` is the answer of `pg_xact_status`, or why there is none.
fn decide(
    result: Result<(), sqlx::Error>,
    status: Result<Option<String>, Unconfirmed>,
) -> CommitOutcome {
    let unknown = |result: Result<(), sqlx::Error>, reason| {
        // When COMMIT itself failed, its error says more than a missing status.
        CommitOutcome::Unknown(match result {
            Err(error) => Unconfirmed::Commit(error),
            Ok(()) => reason,
        })
    };
    match status {
        Err(reason) => unknown(result, reason),
        Ok(status) => match (result, status.as_deref()) {
            (Ok(()), Some("committed")) => CommitOutcome::Committed,
            (Err(error), Some("committed")) => CommitOutcome::AppliedWithError(error),
            (result, Some("aborted")) => CommitOutcome::NotApplied(result.err()),
            // "in progress", or NULL when the commit status of the ID has been discarded.
            (result, _) => unknown(result, Unconfirmed::NotFinal),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failed() -> Result<(), sqlx::Error> {
        Err(sqlx::Error::Protocol("injected".into()))
    }

    fn answer(status: Option<&str>) -> Result<Option<String>, Unconfirmed> {
        Ok(status.map(Into::into))
    }

    #[test]
    fn a_successful_commit_counts_only_when_postgres_reports_it_committed() {
        assert!(matches!(
            decide(Ok(()), answer(Some("committed"))),
            CommitOutcome::Committed
        ));
        // SQLx reports success for a COMMIT that PostgreSQL answered with ROLLBACK.
        assert!(matches!(
            decide(Ok(()), answer(Some("aborted"))),
            CommitOutcome::NotApplied(None)
        ));
        for status in [Some("in progress"), None, Some(""), Some("COMMITTED")] {
            assert!(
                matches!(
                    decide(Ok(()), answer(status)),
                    CommitOutcome::Unknown(Unconfirmed::NotFinal)
                ),
                "{status:?}"
            );
        }
        assert!(matches!(
            decide(Ok(()), Err(Unconfirmed::StatusTimedOut)),
            CommitOutcome::Unknown(Unconfirmed::StatusTimedOut)
        ));
        assert!(matches!(
            decide(Ok(()), Err(Unconfirmed::Status(sqlx::Error::RowNotFound))),
            CommitOutcome::Unknown(Unconfirmed::Status(sqlx::Error::RowNotFound))
        ));
    }

    #[test]
    fn a_failed_commit_is_decided_by_the_final_status_only() {
        assert!(matches!(
            decide(failed(), answer(Some("committed"))),
            CommitOutcome::AppliedWithError(sqlx::Error::Protocol(_))
        ));
        assert!(matches!(
            decide(failed(), answer(Some("aborted"))),
            CommitOutcome::NotApplied(Some(sqlx::Error::Protocol(_)))
        ));
        for status in [
            answer(Some("in progress")),
            answer(None),
            Err(Unconfirmed::StatusTimedOut),
            Err(Unconfirmed::Status(sqlx::Error::RowNotFound)),
        ] {
            assert!(matches!(
                decide(failed(), status),
                CommitOutcome::Unknown(Unconfirmed::Commit(sqlx::Error::Protocol(_)))
            ));
        }
    }
}
