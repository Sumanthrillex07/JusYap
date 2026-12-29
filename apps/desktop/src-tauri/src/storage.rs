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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DictionaryEntry {
    pub id: i64,
    pub preferred_term: String,
    pub spoken_variations: Vec<String>,
    pub category: Option<String>,
    pub notes: Option<String>,
    pub enabled: bool,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DictionaryEntryInput {
    pub preferred_term: String,
    pub spoken_variations: Vec<String>,
    pub category: Option<String>,
    pub notes: Option<String>,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DictionaryImportResult {
    pub imported: usize,
    pub skipped: usize,
    pub errors: Vec<String>,
}

fn normalize_variations(variations: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for raw in variations {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let key = trimmed.to_lowercase();
        if seen.insert(key) {
            out.push(trimmed.to_string());
        }
    }
    out
}

fn clean_optional(val: Option<&str>) -> Option<String> {
    val.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn validate_dictionary_input(
    input: &DictionaryEntryInput,
) -> Result<(String, Vec<String>, Option<String>, Option<String>), String> {
    let preferred = input.preferred_term.trim().to_string();
    if preferred.is_empty() {
        return Err("Preferred term is required.".to_string());
    }
    if preferred.chars().count() > 120 {
        return Err("Preferred term must be 120 characters or fewer.".to_string());
    }
    let variations = normalize_variations(&input.spoken_variations);
    if variations.iter().any(|v| v.chars().count() > 160) {
        return Err("Each spoken variation must be 160 characters or fewer.".to_string());
    }
    let category = clean_optional(input.category.as_deref());
    if category.as_ref().is_some_and(|c| c.chars().count() > 60) {
        return Err("Category must be 60 characters or fewer.".to_string());
    }
    let notes = clean_optional(input.notes.as_deref());
    if notes.as_ref().is_some_and(|n| n.chars().count() > 400) {
        return Err("Notes must be 400 characters or fewer.".to_string());
    }
    Ok((preferred, variations, category, notes))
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
        conn.busy_timeout(std::time::Duration::from_millis(5000))
            .map_err(|e| format!("sqlite busy_timeout failed: {e}"))?;
        // WAL allows concurrent reads while writing and avoids transient locks from
        // antivirus scanners or cloud-synced user profile directories on Windows.
        // Fall back gracefully if a filesystem rejects WAL (e.g. certain network drives).
        let _ = conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;",
        );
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
            CREATE INDEX IF NOT EXISTS idx_recent_created ON recent_transcripts(created_at_ms DESC, id DESC);

            CREATE TABLE IF NOT EXISTS dictionary_entries (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                preferred_term TEXT NOT NULL,
                spoken_variations_json TEXT NOT NULL DEFAULT '[]',
                category TEXT,
                notes TEXT,
                enabled INTEGER NOT NULL DEFAULT 1,
                created_at_ms INTEGER NOT NULL,
                updated_at_ms INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_dict_enabled ON dictionary_entries(enabled);
            CREATE UNIQUE INDEX IF NOT EXISTS idx_dict_term_nocase ON dictionary_entries(preferred_term COLLATE NOCASE);

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value_json TEXT NOT NULL,
                updated_at_ms INTEGER NOT NULL
            );",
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

    pub fn add_dictionary_entry(
        &self,
        input: &DictionaryEntryInput,
        now_ms: i64,
    ) -> Result<DictionaryEntry, String> {
        let (preferred, variations, category, notes) = validate_dictionary_input(input)?;
        let variations_json = serde_json::to_string(&variations)
            .map_err(|e| format!("variation serialization failed: {e}"))?;
        let enabled_int = if input.enabled { 1i64 } else { 0i64 };

        let conn = self.conn.lock().map_err(|_| "sqlite lock poisoned".to_string())?;
        conn.execute(
            "INSERT INTO dictionary_entries
                (preferred_term, spoken_variations_json, category, notes, enabled, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![preferred, variations_json, category, notes, enabled_int, now_ms, now_ms],
        )
        .map_err(|e| {
            let msg = e.to_string();
            if msg.contains("UNIQUE constraint") {
                format!("An entry for '{preferred}' already exists.")
            } else {
                format!("sqlite dictionary insert failed: {e}")
            }
        })?;
        let id = conn.last_insert_rowid();
        Ok(DictionaryEntry {
            id,
            preferred_term: preferred,
            spoken_variations: variations,
            category,
            notes,
            enabled: input.enabled,
            created_at_ms: now_ms,
            updated_at_ms: now_ms,
        })
    }

    pub fn update_dictionary_entry(
        &self,
        id: i64,
        input: &DictionaryEntryInput,
        now_ms: i64,
    ) -> Result<DictionaryEntry, String> {
        let (preferred, variations, category, notes) = validate_dictionary_input(input)?;
        let variations_json = serde_json::to_string(&variations)
            .map_err(|e| format!("variation serialization failed: {e}"))?;
        let enabled_int = if input.enabled { 1i64 } else { 0i64 };

        let conn = self.conn.lock().map_err(|_| "sqlite lock poisoned".to_string())?;
        let changed = conn
            .execute(
                "UPDATE dictionary_entries
                 SET preferred_term = ?1,
                     spoken_variations_json = ?2,
                     category = ?3,
                     notes = ?4,
                     enabled = ?5,
                     updated_at_ms = ?6
                 WHERE id = ?7",
                params![preferred, variations_json, category, notes, enabled_int, now_ms, id],
            )
            .map_err(|e| {
                let msg = e.to_string();
                if msg.contains("UNIQUE constraint") {
                    format!("Another entry for '{preferred}' already exists.")
                } else {
                    format!("sqlite dictionary update failed: {e}")
                }
            })?;
        if changed == 0 {
            return Err(format!("Dictionary entry #{id} not found."));
        }
        let created_at_ms: i64 = conn
            .query_row(
                "SELECT created_at_ms FROM dictionary_entries WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .unwrap_or(now_ms);
        Ok(DictionaryEntry {
            id,
            preferred_term: preferred,
            spoken_variations: variations,
            category,
            notes,
            enabled: input.enabled,
            created_at_ms,
            updated_at_ms: now_ms,
        })
    }

    pub fn set_dictionary_entry_enabled(
        &self,
        id: i64,
        enabled: bool,
        now_ms: i64,
    ) -> Result<bool, String> {
        let conn = self.conn.lock().map_err(|_| "sqlite lock poisoned".to_string())?;
        let changed = conn
            .execute(
                "UPDATE dictionary_entries SET enabled = ?1, updated_at_ms = ?2 WHERE id = ?3",
                params![if enabled { 1i64 } else { 0i64 }, now_ms, id],
            )
            .map_err(|e| format!("sqlite dictionary toggle failed: {e}"))?;
        Ok(changed > 0)
    }

    pub fn delete_dictionary_entry(&self, id: i64) -> Result<bool, String> {
        let conn = self.conn.lock().map_err(|_| "sqlite lock poisoned".to_string())?;
        let changed = conn
            .execute("DELETE FROM dictionary_entries WHERE id = ?1", params![id])
            .map_err(|e| format!("sqlite dictionary delete failed: {e}"))?;
        Ok(changed > 0)
    }

    pub fn list_dictionary_entries(
        &self,
        search: Option<&str>,
        category: Option<&str>,
        enabled_only: bool,
    ) -> Result<Vec<DictionaryEntry>, String> {
        let conn = self.conn.lock().map_err(|_| "sqlite lock poisoned".to_string())?;
        let search_pat = format!("%{}%", search.unwrap_or("").trim());
        let cat_filter = category.unwrap_or("").trim();
        let mut stmt = conn
            .prepare(
                "SELECT id, preferred_term, spoken_variations_json, category, notes, enabled, created_at_ms, updated_at_ms
                 FROM dictionary_entries
                 WHERE (?1 = 0 OR enabled = 1)
                   AND (preferred_term LIKE ?2 OR spoken_variations_json LIKE ?2 OR COALESCE(notes, '') LIKE ?2)
                   AND (?3 = '' OR COALESCE(category, '') = ?3)
                 ORDER BY updated_at_ms DESC, id DESC",
            )
            .map_err(|e| format!("sqlite dictionary prepare failed: {e}"))?;

        let rows = stmt
            .query_map(
                params![if enabled_only { 1i64 } else { 0i64 }, search_pat, cat_filter],
                |r| {
                    let var_json: String = r.get(2)?;
                    let variations: Vec<String> =
                        serde_json::from_str(&var_json).unwrap_or_default();
                    let enabled_int: i64 = r.get(5)?;
                    Ok(DictionaryEntry {
                        id: r.get(0)?,
                        preferred_term: r.get(1)?,
                        spoken_variations: variations,
                        category: r.get(3)?,
                        notes: r.get(4)?,
                        enabled: enabled_int != 0,
                        created_at_ms: r.get(6)?,
                        updated_at_ms: r.get(7)?,
                    })
                },
            )
            .map_err(|e| format!("sqlite dictionary query failed: {e}"))?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("sqlite dictionary row error: {e}"))?);
        }
        Ok(out)
    }

    pub fn import_dictionary_entries(
        &self,
        entries: &[DictionaryEntryInput],
        now_ms: i64,
    ) -> DictionaryImportResult {
        let mut imported = 0usize;
        let mut skipped = 0usize;
        let mut errors = Vec::new();
        for (idx, entry) in entries.iter().enumerate() {
            match self.add_dictionary_entry(entry, now_ms + idx as i64) {
                Ok(_) => imported += 1,
                Err(err) if err.contains("already exists") => skipped += 1,
                Err(err) => errors.push(format!("Entry {}: {err}", idx + 1)),
            }
        }
        DictionaryImportResult {
            imported,
            skipped,
            errors,
        }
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

    /// Persist a non-secret JSON setting value. Callers MUST NEVER pass API keys here.
    pub fn set_setting<T: Serialize>(
        &self,
        key: &str,
        value: &T,
        now_ms: i64,
    ) -> Result<(), String> {
        let trimmed = key.trim();
        if trimmed.is_empty() {
            return Err("Setting key must not be empty.".to_string());
        }
        let value_json = serde_json::to_string(value)
            .map_err(|e| format!("setting serialization failed for '{trimmed}': {e}"))?;
        let conn = self.conn.lock().map_err(|_| "sqlite lock poisoned".to_string())?;
        conn.execute(
            "INSERT INTO settings (key, value_json, updated_at_ms)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET
                 value_json = excluded.value_json,
                 updated_at_ms = excluded.updated_at_ms",
            params![trimmed, value_json, now_ms],
        )
        .map_err(|e| format!("sqlite setting write failed for '{trimmed}': {e}"))?;
        Ok(())
    }

    /// Load a previously saved non-secret setting, returning `Ok(None)` when absent.
    pub fn get_setting<T: for<'de> Deserialize<'de>>(&self, key: &str) -> Result<Option<T>, String> {
        let conn = self.conn.lock().map_err(|_| "sqlite lock poisoned".to_string())?;
        let mut stmt = conn
            .prepare("SELECT value_json FROM settings WHERE key = ?1")
            .map_err(|e| format!("sqlite setting prepare failed: {e}"))?;
        let mut rows = stmt
            .query(params![key.trim()])
            .map_err(|e| format!("sqlite setting query failed: {e}"))?;
        let Some(row) = rows
            .next()
            .map_err(|e| format!("sqlite setting row error: {e}"))?
        else {
            return Ok(None);
        };
        let raw: String = row.get(0).map_err(|e| format!("sqlite setting read failed: {e}"))?;
        serde_json::from_str(&raw)
            .map(Some)
            .map_err(|e| format!("setting decode failed for '{key}': {e}"))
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

    #[test]
    fn dictionary_crud_validation_dedupe_import_and_persistence() {
        let unique = std::env::temp_dir().join(format!(
            "jusyap-dict-test-{}.sqlite3",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&unique);

        let entry_id = {
            let store = HistoryStore::open_path(&unique).expect("open sqlite file");
            // Invalid empty preferred term rejected.
            assert!(store
                .add_dictionary_entry(
                    &DictionaryEntryInput {
                        preferred_term: "   ".to_string(),
                        spoken_variations: vec![],
                        category: None,
                        notes: None,
                        enabled: true,
                    },
                    100
                )
                .is_err());

            let added = store
                .add_dictionary_entry(
                    &DictionaryEntryInput {
                        preferred_term: "LangGraph".to_string(),
                        spoken_variations: vec![
                            "lang graph".to_string(),
                            "Lang Graph".to_string(), // duplicate normalized away
                            "lang graphs".to_string(),
                        ],
                        category: Some("Technology".to_string()),
                        notes: Some("Stateful agent framework".to_string()),
                        enabled: true,
                    },
                    1000,
                )
                .expect("add entry");
            assert_eq!(added.spoken_variations.len(), 2);

            // Case-insensitive duplicate preferred_term rejected.
            assert!(store
                .add_dictionary_entry(
                    &DictionaryEntryInput {
                        preferred_term: "langgraph".to_string(),
                        spoken_variations: vec![],
                        category: None,
                        notes: None,
                        enabled: true,
                    },
                    1100
                )
                .is_err());

            // Batch import adds valid new entry, skips duplicate, reports invalid.
            let imp = store.import_dictionary_entries(
                &[
                    DictionaryEntryInput {
                        preferred_term: "LangGraph".to_string(),
                        spoken_variations: vec![],
                        category: None,
                        notes: None,
                        enabled: true,
                    },
                    DictionaryEntryInput {
                        preferred_term: "pgvector".to_string(),
                        spoken_variations: vec!["pg vector".to_string()],
                        category: Some("Programming".to_string()),
                        notes: None,
                        enabled: true,
                    },
                    DictionaryEntryInput {
                        preferred_term: "".to_string(),
                        spoken_variations: vec![],
                        category: None,
                        notes: None,
                        enabled: true,
                    },
                ],
                2000,
            );
            assert_eq!(imp.imported, 1);
            assert_eq!(imp.skipped, 1);
            assert_eq!(imp.errors.len(), 1);

            // Search by spoken variation & filter by category.
            let by_var = store
                .list_dictionary_entries(Some("lang graphs"), None, false)
                .unwrap();
            assert_eq!(by_var.len(), 1);
            assert_eq!(by_var[0].preferred_term, "LangGraph");

            let prog = store
                .list_dictionary_entries(None, Some("Programming"), true)
                .unwrap();
            assert_eq!(prog.len(), 1);
            assert_eq!(prog[0].preferred_term, "pgvector");

            // Disable hides from enabled_only query.
            assert!(store.set_dictionary_entry_enabled(added.id, false, 3000).unwrap());
            assert_eq!(store.list_dictionary_entries(None, None, true).unwrap().len(), 1);
            assert_eq!(store.list_dictionary_entries(None, None, false).unwrap().len(), 2);

            // Re-enable & update.
            let updated = store
                .update_dictionary_entry(
                    added.id,
                    &DictionaryEntryInput {
                        preferred_term: "LangGraph".to_string(),
                        spoken_variations: vec!["lang graph".to_string(), "lang-graph".to_string()],
                        category: Some("AI Frameworks".to_string()),
                        notes: Some("Updated note".to_string()),
                        enabled: true,
                    },
                    4000,
                )
                .unwrap();
            assert_eq!(updated.category.as_deref(), Some("AI Frameworks"));
            assert_eq!(updated.created_at_ms, 1000);
            added.id
        };

        // Persists across reopen & delete removes permanently.
        let reopened = HistoryStore::open_path(&unique).expect("reopen sqlite file");
        assert_eq!(reopened.list_dictionary_entries(None, None, true).unwrap().len(), 2);
        assert!(reopened.delete_dictionary_entry(entry_id).unwrap());
        assert_eq!(reopened.list_dictionary_entries(None, None, false).unwrap().len(), 1);
        let _ = std::fs::remove_file(&unique);
    }
}
