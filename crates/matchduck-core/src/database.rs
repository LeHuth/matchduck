//! The DuckDB database file and when it's open. Kept open, it's locked for every other
//! process; shared, it's opened per command: read-only for reading, so tools such as
//! Beekeeper can read at the same time, and read-write only to change data.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use duckdb::{AccessMode, Config, Connection};

use crate::error::{Error, Result};

/// New files get the storage format of DuckDB 1.4 (version 67), the newest that
/// Beekeeper's bundled DuckDB reads. A file created in a newer format stays in it.
const STORAGE_COMPATIBILITY_VERSION: &str = "v1.4.0";

#[derive(Clone, Copy)]
pub enum Access {
    Read,
    Write,
}

pub struct Database {
    path: PathBuf,
    shared: AtomicBool,
    /// The open connection while the file is kept open. The lock also runs commands one at a time.
    held: Mutex<Option<Connection>>,
}

impl Database {
    pub fn new(path: PathBuf, shared: bool) -> Database {
        Database {
            path,
            shared: AtomicBool::new(shared),
            held: Mutex::new(None),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn is_shared(&self) -> bool {
        self.shared.load(Ordering::SeqCst)
    }

    /// Sharing closes the kept connection at once; keeping open opens it with the next command.
    pub fn set_shared(&self, shared: bool) {
        let mut held = self.lock();
        self.shared.store(shared, Ordering::SeqCst);
        if shared {
            *held = None;
        }
    }

    /// `access` only matters while shared; a kept connection can always write.
    pub fn with_connection<T>(
        &self,
        access: Access,
        work: impl FnOnce(&Connection) -> Result<T>,
    ) -> Result<T> {
        let mut held = self.lock();
        if self.is_shared() {
            let connection = open(&self.path, access)?;
            return work(&connection);
        }
        let connection = match held.take() {
            Some(connection) => connection,
            None => open(&self.path, Access::Write)?,
        };
        let result = work(&connection);
        *held = Some(connection);
        result
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Connection>> {
        // A panic mid-query leaves DuckDB's own state consistent; the connection stays usable.
        self.held
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Read access falls back to read-write while the file doesn't exist, because read-only
/// can't create it.
fn open(path: &Path, access: Access) -> Result<Connection> {
    let mode = match access {
        Access::Read if path.exists() => AccessMode::ReadOnly,
        _ => AccessMode::ReadWrite,
    };
    let config = Config::default().access_mode(mode)?.with(
        "storage_compatibility_version",
        STORAGE_COMPATIBILITY_VERSION,
    )?;
    Connection::open_with_flags(path, config).map_err(|source| Error::OpenDatabase {
        path: path.to_path_buf(),
        source,
    })
}

/// DuckDB has no error code for this; its message ends "… which is attached in read-only mode!".
pub fn is_read_only_rejection(error: &Error) -> bool {
    matches!(error, Error::DuckDb(source) if source.to_string().contains("attached in read-only mode"))
}

/// Runs `work` in a transaction: all of it takes effect, or none of it.
pub(crate) fn in_transaction<T>(
    connection: &Connection,
    work: impl FnOnce() -> Result<T>,
) -> Result<T> {
    connection.execute_batch("BEGIN TRANSACTION")?;
    let value = match work() {
        Ok(value) => value,
        Err(error) => {
            if let Err(rollback) = connection.execute_batch("ROLLBACK") {
                return Err(Error::Match(format!("{error}. Database rollback also failed ({rollback}).")));
            }
            return Err(error);
        }
    };
    if let Err(error) = connection.execute_batch("COMMIT") {
        // A conflict can already have aborted the transaction. Preserve the commit error.
        let _ = connection.execute_batch("ROLLBACK");
        return Err(error.into());
    }
    Ok(value)
}
