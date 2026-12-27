//! Local SQLite persistence for:
//! 1. Recent transcripts (last 10 final transcripts, persisted locally across restarts,
//!    never storing audio or API keys).
//! 2. Optional full dictation history (disabled by default via `HistoryMode::Off`).

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;

pub const MAX_RECENT_TRANSCRIPTS: usize = 10;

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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecentTranscript {
    pub id: i64,
    pub final_text: String,
    pub writing_mode: Option<String>,
    pub app_name: Option<String>,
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
            CREATE INDEX IF NOT EXISTS idx_history_created ON history(created_at_ms DESC);

            CREATE TABLE IF NOT EXISTS recent_transcripts (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                final_text TEXT NOT NULL,
                writing_mode TEXT,
                app_name TEXT,
                created_at_ms INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_recent_created ON recent_transcripts(created_at_ms DESC, id DESC);",
        )
        .map_err(|e| format!("sqlite schema init failed: {e}"))?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    pub fn record_recent(
        &self,
        final_text: &str,
        writing_mode: Option<&str>,
        app_name: Option<&str>,
        created_at_ms: i64,
    ) -> Result<Option<i64>, String> {
        let trimmed = final_text.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }
        let conn = self.conn.lock().map_err(|_| "sqlite lock poisoned".to_string())?;
        conn.execute(
            "INSERT INTO recent_transcripts (final_text, writing_mode, app_name, created_at_ms)
             VALUES (?1, ?2, ?3, ?4)",
            params![trimmed, writing_mode, app_name, created_at_ms],
        )
        .map_err(|e| format!("sqlite recent insert failed: {e}"))?;
        let row_id = conn.last_insert_rowid();

        // Keep strictly the newest MAX_RECENT_TRANSCRIPTS rows.
        conn.execute(
            "DELETE FROM recent_transcripts
             WHERE id NOT IN (
                 SELECT id FROM recent_transcripts
                 ORDER BY created_at_ms DESC, id DESC
                 LIMIT ?1
             )",
            params![MAX_RECENT_TRANSCRIPTS as i64],
        )
        .map_err(|e| format!("sqlite recent prune failed: {e}"))?;

        Ok(Some(row_id))
    }

    pub fn list_recent(&self) -> Result<Vec<RecentTranscript>, String> {
        let conn = self.conn.lock().map_err(|_| "sqlite lock poisoned".to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, final_text, writing_mode, app_name, created_at_ms
                 FROM recent_transcripts
                 ORDER BY created_at_ms DESC, id DESC
                 LIMIT ?1",
            )
            .map_err(|e| format!("sqlite recent prepare failed: {e}"))?;

        let rows = stmt
            .query_map(params![MAX_RECENT_TRANSCRIPTS as i64], |r| {
                Ok(RecentTranscript {
                    id: r.get(0)?,
                    final_text: r.get(1)?,
                    writing_mode: r.get(2)?,
                    app_name: r.get(3)?,
                    created_at_ms: r.get(4)?,
                })
            })
            .map_err(|e| format!("sqlite recent query failed: {e}"))?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("sqlite recent row error: {e}"))?);
        }
        Ok(out)
    }

    pub fn latest_recent(&self) -> Result<Option<RecentTranscript>, String> {
        Ok(self.list_recent()?.into_iter().next())
    }

    pub fn delete_recent(&self, id: i64) -> Result<bool, String> {
        let conn = self.conn.lock().map_err(|_| "sqlite lock poisoned".to_string())?;
        let changed = conn
            .execute("DELETE FROM recent_transcripts WHERE id = ?1", params![id])
            .map_err(|e| format!("sqlite recent delete failed: {e}"))?;
        Ok(changed > 0)
    }

    pub fn clear_recent(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "sqlite lock poisoned".to_string())?;
        conn.execute("DELETE FROM recent_transcripts", [])
            .map_err(|e| format!("sqlite recent clear failed: {e}"))?;
        Ok(())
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

    #[test]
    fn recent_transcripts_cap_at_ten_and_persist_independent_of_history_mode() {
        let unique = std::env::temp_dir().join(format!(
            "jusyap-recent-test-{}.sqlite3",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&unique);

        {
            let store = HistoryStore::open_path(&unique).expect("open sqlite file");
            // Empty/whitespace text is ignored.
            assert_eq!(store.record_recent("   ", Some("smart"), None, 1).unwrap(), None);

            // Insert 13 transcripts — only newest 10 should remain.
            for i in 1..=13 {
                store
                    .record_recent(&format!("Transcript #{i}"), Some("smart"), Some("Notepad"), i * 100)
                    .unwrap();
            }

            let items = store.list_recent().unwrap();
            assert_eq!(items.len(), MAX_RECENT_TRANSCRIPTS);
            assert_eq!(items[0].final_text, "Transcript #13");
            assert_eq!(items[9].final_text, "Transcript #4");
            // Optional full history remains empty.
            assert!(store.list(None, None, 50).unwrap().is_empty());
        }

        // Re-opening SQLite confirms persistence across restarts.
        let reopened = HistoryStore::open_path(&unique).expect("reopen sqlite file");
        let latest = reopened.latest_recent().unwrap().expect("latest exists");
        assert_eq!(latest.final_text, "Transcript #13");
        assert!(reopened.delete_recent(latest.id).unwrap());
        assert_eq!(reopened.list_recent().unwrap().len(), 9);
        assert_eq!(reopened.latest_recent().unwrap().unwrap().final_text, "Transcript #12");

        reopened.clear_recent().unwrap();
        assert!(reopened.list_recent().unwrap().is_empty());
        let _ = std::fs::remove_file(&unique);
    }
}
