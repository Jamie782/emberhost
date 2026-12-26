//! SQLite persistence. Migrations are append-only and tracked by `user_version`.

use crate::error::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{de::DeserializeOwned, Serialize};
use std::{path::Path, sync::Mutex};

const MIGRATIONS: &[&str] = &["
CREATE TABLE servers (
  id TEXT PRIMARY KEY, position INTEGER NOT NULL, config TEXT NOT NULL,
  last_status TEXT NOT NULL DEFAULT 'stopped', pid INTEGER, pid_started INTEGER
);
CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE backups (
  id TEXT PRIMARY KEY, server_id TEXT NOT NULL, created_at TEXT NOT NULL, data TEXT NOT NULL
);
CREATE INDEX backups_server ON backups(server_id, created_at);
CREATE TABLE crashes (
  id TEXT PRIMARY KEY, server_id TEXT NOT NULL, created_at TEXT NOT NULL,
  dismissed INTEGER NOT NULL DEFAULT 0, data TEXT NOT NULL
);
CREATE INDEX crashes_server ON crashes(server_id, created_at);
CREATE TABLE content (
  server_id TEXT NOT NULL, file TEXT NOT NULL, data TEXT NOT NULL,
  PRIMARY KEY (server_id, file)
);
"];

pub struct Db(Mutex<Connection>);

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;")?;
        Self::init(conn)
    }

    pub fn memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Self> {
        let current: usize = conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? as usize;
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(current) {
            let tx = conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", (i + 1) as i64)?;
            tx.commit()?;
        }
        Ok(Self(Mutex::new(conn)))
    }

    /// Run a closure with exclusive access to the connection.
    pub fn with<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Result<T> {
        let guard = self.0.lock().unwrap_or_else(|p| p.into_inner());
        Ok(f(&guard)?)
    }

    pub fn get_setting<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let raw: Option<String> = self.with(|c| {
            c.query_row("SELECT value FROM settings WHERE key=?1", [key], |r| r.get(0)).optional()
        })?;
        Ok(match raw {
            Some(s) => Some(serde_json::from_str(&s)?),
            None => None,
        })
    }

    pub fn set_setting<T: Serialize>(&self, key: &str, value: &T) -> Result<()> {
        let raw = serde_json::to_string(value)?;
        self.with(|c| {
            c.execute(
                "INSERT INTO settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=?2",
                params![key, raw],
            )
        })?;
        Ok(())
    }

    /// Load every JSON document returned by a single-column query, skipping
    /// rows an older or newer version wrote in a shape we cannot read.
    pub fn docs<T: DeserializeOwned>(&self, sql: &str, args: impl rusqlite::Params) -> Result<Vec<T>> {
        let rows: Vec<String> = self.with(|c| {
            let mut st = c.prepare(sql)?;
            let rows = st.query_map(args, |r| r.get(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })?;
        Ok(rows
            .iter()
            .filter_map(|s| serde_json::from_str(s).map_err(|e| log::warn!("unreadable row: {e}")).ok())
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_and_survive_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.db");
        Db::open(&path).unwrap().set_setting("k", &vec![1, 2]).unwrap();
        let db = Db::open(&path).unwrap();
        assert_eq!(db.get_setting::<Vec<i32>>("k").unwrap(), Some(vec![1, 2]));
        assert_eq!(db.get_setting::<Vec<i32>>("missing").unwrap(), None);
    }
}
