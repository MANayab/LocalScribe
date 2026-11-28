//! Database connection pool.

use anyhow::{Context, Result};
use dirs;
use rusqlite::Connection;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// Execute a PRAGMA that may or may not return rows.
fn exec_pragma(conn: &Connection, sql: &str) -> Result<()> {
    match conn.execute(sql, []) {
        Ok(_) => Ok(()),
        Err(e) => {
            if e.to_string().contains("Execute returned results") {
                let mut stmt = conn.prepare(sql)?;
                let mut rows = stmt.query([])?;
                while rows.next()?.is_some() {}
                Ok(())
            } else {
                Err(e).context(format!("Failed to execute pragma: {}", sql))
            }
        }
    }
}

/// Simple connection pool for SQLite.
/// For SQLite, a "pool" is typically just a single connection with proper configuration,
/// or a small pool of connections. This implementation uses a single shared connection
/// with a mutex for thread safety, which is appropriate for SQLite's locking model.
#[derive(Clone)]
pub struct Pool {
    db_path: PathBuf,
    conn: Arc<Mutex<Connection>>,
}

impl Pool {
    /// Create a new pool with the default database path.
    pub fn new() -> Result<Self> {
        let db_path = default_db_path()?;
        Self::with_path(db_path)
    }

    /// Create a new pool with a custom database path.
    pub fn with_path<P: Into<PathBuf>>(path: P) -> Result<Self> {
        let db_path = path.into();

        // Ensure parent directory exists
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent).context("Failed to create database directory")?;
        }

        let conn = Connection::open(&db_path).context("Failed to open database connection")?;

        // Configure connection
        exec_pragma(&conn, "PRAGMA journal_mode = WAL")?;
        exec_pragma(&conn, "PRAGMA busy_timeout = 5000")?;
        exec_pragma(&conn, "PRAGMA synchronous = NORMAL")?;
        exec_pragma(&conn, "PRAGMA foreign_keys = ON")?;

        Ok(Self {
            db_path,
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    /// Get a reference to the connection (locked).
    /// For simple use cases, this provides the connection directly.
    pub fn get(&self) -> Result<rusqlite::Connection> {
        // For SQLite with WAL mode, we return a new connection to the same database file.
        // This is simpler and works well with WAL mode.
        let conn = Connection::open(&self.db_path).context("Failed to open database connection")?;
        exec_pragma(&conn, "PRAGMA journal_mode = WAL")?;
        exec_pragma(&conn, "PRAGMA busy_timeout = 5000")?;
        exec_pragma(&conn, "PRAGMA synchronous = NORMAL")?;
        exec_pragma(&conn, "PRAGMA foreign_keys = ON")?;
        Ok(conn)
    }

    /// Get the database path.
    pub fn path(&self) -> &PathBuf {
        &self.db_path
    }
}

impl Default for Pool {
    fn default() -> Self {
        Self::new().expect("Failed to create default pool")
    }
}

/// Get the default database path in the user's data directory.
fn default_db_path() -> Result<PathBuf> {
    let data_dir = dirs::data_dir()
        .context("Failed to determine data directory")?
        .join("localscribe");
    Ok(data_dir.join("localscribe.db"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_pool_creation() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("test.db");
        let pool = Pool::with_path(&db_path).unwrap();
        assert_eq!(pool.path(), &db_path);
    }

    #[test]
    fn test_pool_get_connection() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("test.db");
        let pool = Pool::with_path(&db_path).unwrap();
        let conn = pool.get().unwrap();

        // Verify connection works
        let count: i64 = conn.query_row("SELECT 1", [], |row| row.get(0)).unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn test_multiple_connections_same_db() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("test.db");
        let pool = Pool::with_path(&db_path).unwrap();

        // Get multiple connections - they should all work
        let conn1 = pool.get().unwrap();
        let conn2 = pool.get().unwrap();

        conn1.execute("CREATE TABLE test (id INTEGER)", []).unwrap();
        conn1.execute("INSERT INTO test VALUES (1)", []).unwrap();

        let count: i64 = conn2
            .query_row("SELECT COUNT(*) FROM test", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }
}
