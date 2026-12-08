use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DictationEntry {
    pub id: String,
    pub text: String,
    pub created_at: String,
    pub duration_sec: f64,
    pub word_count: usize,
    pub model_id: String,
    pub model_name: String,
    pub language: String,
    pub target_app: Option<String>,
    #[serde(default)]
    pub audio_file: Option<String>,
    #[serde(default)]
    pub saved: bool,
}

pub struct HistoryStore {
    conn: Mutex<Connection>,
    data_dir: PathBuf,
}

impl HistoryStore {
    pub fn open(data_dir: &Path) -> Result<Self, String> {
        fs::create_dir_all(data_dir).map_err(|e| e.to_string())?;
        let db_path = data_dir.join("voca.db");
        let conn = Connection::open(&db_path).map_err(|e| format!("Failed to open voca.db: {e}"))?;

        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS dictations (
                id TEXT PRIMARY KEY,
                text TEXT NOT NULL,
                created_at TEXT NOT NULL,
                duration_sec REAL NOT NULL,
                word_count INTEGER NOT NULL,
                model_id TEXT NOT NULL,
                model_name TEXT NOT NULL,
                language TEXT NOT NULL,
                target_app TEXT,
                audio_file TEXT,
                saved INTEGER NOT NULL DEFAULT 0
            );
            CREATE INDEX IF NOT EXISTS idx_dictations_created_at
                ON dictations (created_at DESC);",
        )
        .map_err(|e| format!("Failed to init history schema: {e}"))?;

        let store = Self {
            conn: Mutex::new(conn),
            data_dir: data_dir.to_path_buf(),
        };
        store.migrate_legacy_json_if_empty()?;
        Ok(store)
    }

    fn migrate_legacy_json_if_empty(&self) -> Result<(), String> {
        let legacy_path = self.data_dir.join("dictations.json");
        if !legacy_path.is_file() {
            return Ok(());
        }

        let count: i64 = {
            let conn = self.conn.lock().map_err(|e| e.to_string())?;
            conn.query_row("SELECT COUNT(*) FROM dictations", [], |row| row.get(0))
                .map_err(|e| e.to_string())?
        };
        if count > 0 {
            return Ok(());
        }

        let raw = fs::read_to_string(&legacy_path).map_err(|e| e.to_string())?;
        let items: Vec<DictationEntry> = serde_json::from_str(&raw).unwrap_or_default();
        {
            let mut conn = self.conn.lock().map_err(|e| e.to_string())?;
            let tx = conn.transaction().map_err(|e| e.to_string())?;
            for entry in items {
                tx.execute(
                    "INSERT OR IGNORE INTO dictations
                     (id, text, created_at, duration_sec, word_count, model_id, model_name, language, target_app, audio_file, saved)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                    params![
                        entry.id,
                        entry.text,
                        entry.created_at,
                        entry.duration_sec,
                        entry.word_count as i64,
                        entry.model_id,
                        entry.model_name,
                        entry.language,
                        entry.target_app,
                        entry.audio_file,
                        if entry.saved { 1 } else { 0 },
                    ],
                )
                .map_err(|e| e.to_string())?;
            }
            tx.commit().map_err(|e| e.to_string())?;
        }

        let migrated_path = self.data_dir.join("dictations.json.migrated");
        let _ = fs::rename(&legacy_path, migrated_path);
        Ok(())
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn get(&self, id: &str) -> Result<Option<DictationEntry>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.query_row(
            "SELECT id, text, created_at, duration_sec, word_count, model_id, model_name, language, target_app, audio_file, saved
             FROM dictations WHERE id = ?1",
            params![id],
            |row| {
                Ok(DictationEntry {
                    id: row.get(0)?,
                    text: row.get(1)?,
                    created_at: row.get(2)?,
                    duration_sec: row.get(3)?,
                    word_count: row.get::<_, i64>(4)?.max(0) as usize,
                    model_id: row.get(5)?,
                    model_name: row.get(6)?,
                    language: row.get(7)?,
                    target_app: row.get(8)?,
                    audio_file: row.get(9)?,
                    saved: row.get::<_, i64>(10)? != 0,
                })
            },
        )
        .optional()
        .map_err(|e| e.to_string())
    }

    pub fn insert(&self, entry: &DictationEntry) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT OR REPLACE INTO dictations
             (id, text, created_at, duration_sec, word_count, model_id, model_name, language, target_app, audio_file, saved)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                entry.id,
                entry.text,
                entry.created_at,
                entry.duration_sec,
                entry.word_count as i64,
                entry.model_id,
                entry.model_name,
                entry.language,
                entry.target_app,
                entry.audio_file,
                if entry.saved { 1 } else { 0 },
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list(
        &self,
        limit: Option<usize>,
        before_created_at: Option<&str>,
    ) -> Result<Vec<DictationEntry>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let lim = limit.unwrap_or(500).min(2000) as i64;
        let map_row = |row: &rusqlite::Row<'_>| -> rusqlite::Result<DictationEntry> {
            Ok(DictationEntry {
                id: row.get(0)?,
                text: row.get(1)?,
                created_at: row.get(2)?,
                duration_sec: row.get(3)?,
                word_count: row.get::<_, i64>(4)?.max(0) as usize,
                model_id: row.get(5)?,
                model_name: row.get(6)?,
                language: row.get(7)?,
                target_app: row.get(8)?,
                audio_file: row.get(9)?,
                saved: row.get::<_, i64>(10)? != 0,
            })
        };

        let mut out = Vec::new();
        if let Some(cursor) = before_created_at {
            let mut stmt = conn
                .prepare(
                    "SELECT id, text, created_at, duration_sec, word_count, model_id, model_name, language, target_app, audio_file, saved
                     FROM dictations
                     WHERE created_at < ?1
                     ORDER BY created_at DESC
                     LIMIT ?2",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![cursor, lim], map_row)
                .map_err(|e| e.to_string())?;
            for item in rows {
                out.push(item.map_err(|e| e.to_string())?);
            }
        } else {
            let mut stmt = conn
                .prepare(
                    "SELECT id, text, created_at, duration_sec, word_count, model_id, model_name, language, target_app, audio_file, saved
                     FROM dictations
                     ORDER BY created_at DESC
                     LIMIT ?1",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![lim], map_row)
                .map_err(|e| e.to_string())?;
            for item in rows {
                out.push(item.map_err(|e| e.to_string())?);
            }
        }
        Ok(out)
    }

    pub fn delete(&self, id: &str) -> Result<(), String> {
        let audio_file: Option<String> = {
            let conn = self.conn.lock().map_err(|e| e.to_string())?;
            let existing: Option<Option<String>> = conn
                .query_row(
                    "SELECT audio_file FROM dictations WHERE id = ?1",
                    params![id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|e| e.to_string())?;
            conn.execute("DELETE FROM dictations WHERE id = ?1", params![id])
                .map_err(|e| e.to_string())?;
            existing.flatten()
        };

        if let Some(rel) = audio_file {
            self.remove_recording_file(&rel);
        }
        Ok(())
    }

    pub fn clear(&self) -> Result<(), String> {
        let audio_files: Vec<String> = {
            let conn = self.conn.lock().map_err(|e| e.to_string())?;
            let mut stmt = conn
                .prepare("SELECT audio_file FROM dictations WHERE audio_file IS NOT NULL")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(|e| e.to_string())?;
            let mut collected = Vec::new();
            for row in rows.flatten() {
                collected.push(row);
            }
            conn.execute("DELETE FROM dictations", [])
                .map_err(|e| e.to_string())?;
            collected
        };

        for rel in audio_files {
            self.remove_recording_file(&rel);
        }
        Ok(())
    }

    fn remove_recording_file(&self, filename: &str) {
        let Some(name) = Path::new(filename).file_name() else {
            return;
        };
        let target = self.data_dir.join("recordings").join(name);
        if target.is_file() {
            let _ = fs::remove_file(target);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_entry(id: &str, created_at: &str, audio_file: Option<&str>) -> DictationEntry {
        DictationEntry {
            id: id.to_string(),
            text: format!("Hello {id}"),
            created_at: created_at.to_string(),
            duration_sec: 2.5,
            word_count: 2,
            model_id: "whisper-small".to_string(),
            model_name: "Whisper Small".to_string(),
            language: "en".to_string(),
            target_app: Some("Active App".to_string()),
            audio_file: audio_file.map(|s| s.to_string()),
            saved: false,
        }
    }

    #[test]
    fn insert_paginate_and_delete_removes_wav() {
        let dir = std::env::temp_dir().join(format!("voca-history-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(dir.join("recordings")).unwrap();
        let wav = dir.join("recordings").join("clip-1.wav");
        fs::write(&wav, b"RIFF0000").unwrap();

        let store = HistoryStore::open(&dir).unwrap();
        store
            .insert(&sample_entry("1", "2026-12-06T10:00:00Z", Some("clip-1.wav")))
            .unwrap();
        store
            .insert(&sample_entry("2", "2026-12-06T10:05:00Z", None))
            .unwrap();
        store
            .insert(&sample_entry("3", "2026-12-06T10:10:00Z", None))
            .unwrap();

        let page1 = store.list(Some(2), None).unwrap();
        assert_eq!(page1.len(), 2);
        assert_eq!(page1[0].id, "3");
        assert_eq!(page1[1].id, "2");

        let page2 = store.list(Some(2), Some(&page1[1].created_at)).unwrap();
        assert_eq!(page2.len(), 1);
        assert_eq!(page2[0].id, "1");

        store.delete("1").unwrap();
        assert!(!wav.exists());
        assert_eq!(store.list(None, None).unwrap().len(), 2);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn migrates_legacy_dictations_json() {
        let dir = std::env::temp_dir().join(format!("voca-migrate-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let legacy = vec![sample_entry("legacy-1", "2026-12-05T08:00:00Z", None)];
        fs::write(
            dir.join("dictations.json"),
            serde_json::to_string(&legacy).unwrap(),
        )
        .unwrap();

        let store = HistoryStore::open(&dir).unwrap();
        let loaded = store.list(None, None).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].id, "legacy-1");
        assert!(dir.join("dictations.json.migrated").exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
