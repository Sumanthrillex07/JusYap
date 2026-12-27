//! Local SQLite persistence for optional dictation history.
//!
//! Privacy invariants:
//! - History is DISABLED by default (`HistoryMode::Off`).
//! - `Basic` stores only final text + timestamp.
//! - `Advanced` stores original text, final text, timestamp, writing mode, app name, and provider.
//! - Audio and API keys are NEVER stored in SQLite.
//! - Local-only; no cloud sync.

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum HistoryMode {
    Off,
    Basic,
    Advanced,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: i64,
    pub original_text: Option<String>,
    pub final_text: String,
    pub writing_mode: Option<String>,
    pub app_name: Option<String>,
    pub provider_id: Option<String>,
    pub created_at_ms: i64,
}

pub struct HistoryStore {
    conn: Mutex<Connection>,
}

impl HistoryStore {
    pub fn open_path(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(path).map_err(|e| format!("sqlite open failed: {e}"))?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory().map_err(|e| format!("sqlite open failed: {e}"))?;
        Self::init(conn)
    }

    fn init(conn: Connection) -> Result<Self, String> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                original_text TEXT,
                final_text TEXT NOT NULL,
                writing_mode TEXT,
                app_name TEXT,
                provider_id TEXT,
                created_at_ms INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_history_created ON history(created_at_ms DESC);",
        )
        .map_err(|e| format!("sqlite schema init failed: {e}"))?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    pub fn record(
        &self,
        mode: HistoryMode,
        final_text: &str,
        original_text: Option<&str>,
        writing_mode: Option<&str>,
        app_name: Option<&str>,
        provider_id: Option<&str>,
        created_at_ms: i64,
    ) -> Result<Option<i64>, String> {
        if mode == HistoryMode::Off || final_text.trim().is_empty() {
            return Ok(None);
        }
        let (orig, wm, app, prov) = match mode {
            HistoryMode::Off => unreachable!(),
            HistoryMode::Basic => (None, None, None, None),
            HistoryMode::Advanced => (original_text, writing_mode, app_name, provider_id),
        };
        let conn = self.conn.lock().map_err(|_| "sqlite lock poisoned".to_string())?;
        conn.execute(
            "INSERT INTO history (original_text, final_text, writing_mode, app_name, provider_id, created_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![orig, final_text, wm, app, prov, created_at_ms],
        )
        .map_err(|e| format!("sqlite insert failed: {e}"))?;
        Ok(Some(conn.last_insert_rowid()))
    }

    pub fn list(
        &self,
        search: Option<&str>,
        app_filter: Option<&str>,
        limit: i64,
    ) -> Result<Vec<HistoryEntry>, String> {
        let conn = self.conn.lock().map_err(|_| "sqlite lock poisoned".to_string())?;
        let search_pat = format!("%{}%", search.unwrap_or("").trim());
        let app_pat = format!("%{}%", app_filter.unwrap_or("").trim());
        let mut stmt = conn
            .prepare(
                "SELECT id, original_text, final_text, writing_mode, app_name, provider_id, created_at_ms
                 FROM history
                 WHERE (final_text LIKE ?1 OR COALESCE(original_text, '') LIKE ?1)
                   AND COALESCE(app_name, '') LIKE ?2
                 ORDER BY created_at_ms DESC
                 LIMIT ?3",
            )
            .map_err(|e| format!("sqlite query prepare failed: {e}"))?;

        let rows = stmt
            .query_map(params![search_pat, app_pat, limit.clamp(1, 500)], |r| {
                Ok(HistoryEntry {
                    id: r.get(0)?,
                    original_text: r.get(1)?,
                    final_text: r.get(2)?,
                    writing_mode: r.get(3)?,
                    app_name: r.get(4)?,
                    provider_id: r.get(5)?,
                    created_at_ms: r.get(6)?,
                })
            })
            .map_err(|e| format!("sqlite query failed: {e}"))?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("sqlite row error: {e}"))?);
        }
        Ok(out)
    }

    pub fn delete(&self, id: i64) -> Result<bool, String> {
        let conn = self.conn.lock().map_err(|_| "sqlite lock poisoned".to_string())?;
        let changed = conn
            .execute("DELETE FROM history WHERE id = ?1", params![id])
            .map_err(|e| format!("sqlite delete failed: {e}"))?;
        Ok(changed > 0)
    }

    pub fn clear_all(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "sqlite lock poisoned".to_string())?;
        conn.execute("DELETE FROM history", [])
            .map_err(|e| format!("sqlite clear failed: {e}"))?;
        Ok(())
    }

    pub fn prune_older_than(&self, cutoff_ms: i64) -> Result<usize, String> {
        let conn = self.conn.lock().map_err(|_| "sqlite lock poisoned".to_string())?;
        conn.execute("DELETE FROM history WHERE created_at_ms < ?1", params![cutoff_ms])
            .map_err(|e| format!("sqlite prune failed: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_off_basic_advanced_and_retention() {
        let store = HistoryStore::open_in_memory().expect("in-memory sqlite");

        // Off mode stores nothing.
        assert_eq!(
            store
                .record(HistoryMode::Off, "secret", Some("secret"), Some("smart"), Some("Slack"), Some("groq"), 1000)
                .unwrap(),
            None
        );
        assert!(store.list(None, None, 50).unwrap().is_empty());

        // Basic stores only final text + timestamp.
        store
            .record(HistoryMode::Basic, "Final note", Some("Raw note"), Some("smart"), Some("Notion"), Some("groq"), 2000)
            .unwrap();
        let basic = store.list(None, None, 50).unwrap();
        assert_eq!(basic.len(), 1);
        assert_eq!(basic[0].original_text, None);
        assert_eq!(basic[0].app_name, None);

        // Advanced stores full metadata.
        store
            .record(HistoryMode::Advanced, "Polished email", Some("raw email"), Some("professional"), Some("Gmail"), Some("openai"), 5000)
            .unwrap();
        let gmail = store.list(Some("Polished"), Some("Gmail"), 50).unwrap();
        assert_eq!(gmail.len(), 1);
        assert_eq!(gmail[0].original_text.as_deref(), Some("raw email"));

        // Retention prune removes entries older than cutoff.
        assert_eq!(store.prune_older_than(3000).unwrap(), 1);
        assert_eq!(store.list(None, None, 50).unwrap().len(), 1);

        // Clear all wipes table.
        store.clear_all().unwrap();
        assert!(store.list(None, None, 50).unwrap().is_empty());
    }
}
