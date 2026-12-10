//! Pooled connections whose way back to the pool has a deadline.
//!
//! SQLx 0.9.1 returns a dropped `PoolConnection` to the pool in a task of its own. The task
//! first pings the session (a `Sync`, then it waits for `ReadyForQuery`) with no time limit,
//! and the connection keeps its pool slot until the ping answers. A session that never answers
//! keeps the slot for good, and `Pool::close` waits for that slot forever.
//!
//! [`PooledConnection`] goes back the same way, through SQLx's own return (`return_to_pool`,
//! the procedure SQLx's drop runs), but within [`RETURN_TIMEOUT`]. At the deadline the return
//! is dropped: the connection it owns is closed and its slot freed, as when SQLx's return fails.
//! A connection whose state is unknown is never returned: it is closed without the ping.
//!
//! Both need a Tokio runtime to run on. A connection dropped outside one, such as within a
//! request future dropped by a thread that is not running it, is dropped unreturned instead:
//! SQLx's close would panic there, as it spawns a task (`sqlx::rt::spawn`).
//!
//! That drop spawns nothing only while the pool's `min_connections` is 0: above it, SQLx's own
//! drop of the emptied `PoolConnection` spawns a task to open a replacement. So a
//! [`PooledConnection`] is only ever made from such a pool ([`check_pool`], R2-N02). A pool's
//! options are fixed when it is built, and its clones share them.

use sqlx::{PgPool, Postgres, pool::PoolConnection};
use tokio::{runtime::Handle, time::timeout};

use super::{RETURN_TIMEOUT, StorageError, classify};

/// Refuses a pool that IE cannot use: one whose `min_connections` is not 0 (R2-N02). Read with
/// SQLx's own accessor; nothing is connected or changed.
pub(super) fn check_pool(pool: &PgPool) -> Result<(), StorageError> {
    if pool.options().get_min_connections() != 0 {
        return Err(StorageError::PoolMinConnections);
    }
    Ok(())
}

/// A connection checked out of the pool for one piece of work. Dropped settled, it goes back
/// to the pool if SQLx's ping on the way answers within [`RETURN_TIMEOUT`], and is closed
/// otherwise. Dropped unsettled, its session may still owe answers or be in an unknown state:
/// it is closed without the ping, in the background, within SQLx's limit of 5 seconds. Dropped
/// outside a Tokio runtime, it is closed at once either way, and its slot is freed.
pub(crate) struct PooledConnection {
    pub(super) conn: PoolConnection<Postgres>,
    pub(super) unsettled: bool,
}

impl PooledConnection {
    /// Checks out a connection of `pool`, after [`check_pool`]: every way a pool reaches this
    /// type goes through here.
    pub(super) async fn acquire(pool: &PgPool) -> Result<Self, StorageError> {
        check_pool(pool)?;
        Ok(Self {
            conn: pool.acquire().await.map_err(classify)?,
            unsettled: false,
        })
    }
}

impl Drop for PooledConnection {
    fn drop(&mut self) {
        // Takes the connection out of `self.conn` with its slot (SQLx does so before the return
        // first runs, sqlx#1396), so dropping `self.conn` next returns nothing. Dropping
        // `returning` drops the connection: its socket closes without a goodbye, and its slot is
        // freed. Nothing is pinged or reused.
        let Ok(runtime) = Handle::try_current() else {
            // No runtime to run SQLx's close or the return on, so neither is started: the
            // connection is dropped unreturned, settled or not. This needs no runtime, as the
            // pool keeps `min_connections` at 0 (`acquire`): above it, SQLx's drop spawns a
            // replacement.
            drop(self.conn.return_to_pool());
            return;
        };
        if self.unsettled {
            // SQLx's drop spawns the close on the current runtime.
            self.conn.close_on_drop();
            return;
        }
        let returning = self.conn.return_to_pool();
        runtime.spawn(async move {
            if timeout(RETURN_TIMEOUT, returning).await.is_err() {
                tracing::warn!(
                    "a PostgreSQL connection did not answer on its way back to the pool \
                     within {RETURN_TIMEOUT:?} and was closed"
                );
            }
        });
    }
}
