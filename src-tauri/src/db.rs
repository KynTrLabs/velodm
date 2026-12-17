use crate::models::{
    AppSettings, Category, DownloadHeaders, DownloadStatus, DownloadTask, QueueConfig, SegmentState,
};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use std::sync::{Arc, Mutex};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Database lock poisoned")]
    LockPoisoned,
}

pub type DbResult<T> = Result<T, DbError>;

#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    pub fn open<P: AsRef<Path>>(path: P) -> DbResult<Self> {
        if let Some(parent) = path.as_ref().parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;",
        )?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.init_schema()?;
        Ok(db)
    }

    pub fn open_in_memory() -> DbResult<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> DbResult<()> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS downloads (
                id TEXT PRIMARY KEY,
                url TEXT NOT NULL,
                filename TEXT NOT NULL,
                save_dir TEXT NOT NULL,
                file_path TEXT NOT NULL,
                category TEXT NOT NULL,
                status TEXT NOT NULL,
                total_bytes INTEGER NOT NULL DEFAULT 0,
                downloaded_bytes INTEGER NOT NULL DEFAULT 0,
                segments_count INTEGER NOT NULL DEFAULT 8,
                accept_ranges INTEGER NOT NULL DEFAULT 0,
                etag TEXT,
                mime_type TEXT,
                headers_json TEXT NOT NULL DEFAULT '{}',
                speed_limit_bps INTEGER NOT NULL DEFAULT 0,
                error_message TEXT,
                is_media_task INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL,
                completed_at INTEGER
            );

            CREATE TABLE IF NOT EXISTS segments (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                download_id TEXT NOT NULL,
                segment_index INTEGER NOT NULL,
                start_byte INTEGER NOT NULL,
                end_byte INTEGER NOT NULL,
                downloaded_bytes INTEGER NOT NULL DEFAULT 0,
                status TEXT NOT NULL DEFAULT 'pending',
                FOREIGN KEY (download_id) REFERENCES downloads(id) ON DELETE CASCADE,
                UNIQUE(download_id, segment_index)
            );

            CREATE TABLE IF NOT EXISTS kv_store (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_segments_download_id ON segments(download_id);
            CREATE INDEX IF NOT EXISTS idx_downloads_status ON downloads(status);
            ",
        )?;
        Ok(())
    }

    pub fn insert_download(&self, task: &DownloadTask) -> DbResult<()> {
        let mut conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let tx = conn.transaction()?;
        let headers_json = serde_json::to_string(&task.headers)?;

        tx.execute(
            "INSERT INTO downloads (
                id, url, filename, save_dir, file_path, category, status,
                total_bytes, downloaded_bytes, segments_count, accept_ranges,
                etag, mime_type, headers_json, speed_limit_bps, error_message,
                is_media_task, created_at, completed_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)",
            params![
                task.id,
                task.url,
                task.filename,
                task.save_dir,
                task.file_path,
                task.category.as_str(),
                task.status.as_str(),
                task.total_bytes as i64,
                task.downloaded_bytes as i64,
                task.segments_count as i64,
                if task.accept_ranges { 1 } else { 0 },
                task.etag,
                task.mime_type,
                headers_json,
                task.speed_limit_bps as i64,
                task.error_message,
                if task.is_media_task { 1 } else { 0 },
                task.created_at,
                task.completed_at,
            ],
        )?;

        for seg in &task.segments {
            tx.execute(
                "INSERT INTO segments (download_id, segment_index, start_byte, end_byte, downloaded_bytes, status)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    task.id,
                    seg.segment_index as i64,
                    seg.start_byte as i64,
                    seg.end_byte as i64,
                    seg.downloaded_bytes as i64,
                    seg.status,
                ],
            )?;
        }

        tx.commit()?;
        Ok(())
    }

    pub fn get_download(&self, id: &str) -> DbResult<Option<DownloadTask>> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT id, url, filename, save_dir, file_path, category, status,
                    total_bytes, downloaded_bytes, segments_count, accept_ranges,
                    etag, mime_type, headers_json, speed_limit_bps, error_message,
                    is_media_task, created_at, completed_at
             FROM downloads WHERE id = ?1",
        )?;

        let task_opt = stmt
            .query_row(params![id], |row| Self::row_to_task(row))
            .optional()?;

        if let Some(mut task) = task_opt {
            task.segments = Self::load_segments_inner(&conn, &task.id)?;
            Ok(Some(task))
        } else {
            Ok(None)
        }
    }

    pub fn list_downloads(&self) -> DbResult<Vec<DownloadTask>> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT id, url, filename, save_dir, file_path, category, status,
                    total_bytes, downloaded_bytes, segments_count, accept_ranges,
                    etag, mime_type, headers_json, speed_limit_bps, error_message,
                    is_media_task, created_at, completed_at
             FROM downloads ORDER BY created_at DESC",
        )?;

        let rows = stmt.query_map([], |row| Self::row_to_task(row))?;
        let mut tasks = Vec::new();
        for row in rows {
            let mut task = row?;
            task.segments = Self::load_segments_inner(&conn, &task.id)?;
            tasks.push(task);
        }
        Ok(tasks)
    }

    pub fn update_download_status(
        &self,
        id: &str,
        status: DownloadStatus,
        error_message: Option<&str>,
        completed_at: Option<i64>,
    ) -> DbResult<()> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "UPDATE downloads SET status = ?2, error_message = ?3, completed_at = COALESCE(?4, completed_at) WHERE id = ?1",
            params![id, status.as_str(), error_message, completed_at],
        )?;
        Ok(())
    }

    pub fn update_download_progress(
        &self,
        id: &str,
        downloaded_bytes: u64,
        total_bytes: u64,
    ) -> DbResult<()> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "UPDATE downloads SET downloaded_bytes = ?2, total_bytes = ?3 WHERE id = ?1",
            params![id, downloaded_bytes as i64, total_bytes as i64],
        )?;
        Ok(())
    }

    pub fn update_download_file_path(
        &self,
        id: &str,
        filename: &str,
        file_path: &str,
    ) -> DbResult<()> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "UPDATE downloads SET filename = ?2, file_path = ?3 WHERE id = ?1",
            params![id, filename, file_path],
        )?;
        Ok(())
    }

    pub fn update_download_speed_limit(&self, id: &str, speed_limit_bps: u64) -> DbResult<()> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "UPDATE downloads SET speed_limit_bps = ?2 WHERE id = ?1",
            params![id, speed_limit_bps as i64],
        )?;
        Ok(())
    }

    pub fn update_download_url(
        &self,
        id: &str,
        url: &str,
        headers: &DownloadHeaders,
        etag: Option<&str>,
    ) -> DbResult<()> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let headers_json = serde_json::to_string(headers)?;
        conn.execute(
            "UPDATE downloads SET url = ?2, headers_json = ?3, etag = COALESCE(?4, etag), error_message = NULL WHERE id = ?1",
            params![id, url, headers_json, etag],
        )?;
        Ok(())
    }

    pub fn update_download_segments_count(&self, id: &str, count: u32) -> DbResult<()> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "UPDATE downloads SET segments_count = ?2 WHERE id = ?1",
            params![id, count as i64],
        )?;
        Ok(())
    }

    pub fn replace_segments(&self, download_id: &str, segments: &[SegmentState]) -> DbResult<()> {
        let mut conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM segments WHERE download_id = ?1", params![download_id])?;
        for seg in segments {
            tx.execute(
                "INSERT INTO segments (download_id, segment_index, start_byte, end_byte, downloaded_bytes, status)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    download_id,
                    seg.segment_index as i64,
                    seg.start_byte as i64,
                    seg.end_byte as i64,
                    seg.downloaded_bytes as i64,
                    seg.status,
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn update_segment_progress(
        &self,
        download_id: &str,
        segment_index: u32,
        downloaded_bytes: u64,
        status: &str,
    ) -> DbResult<()> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "UPDATE segments SET downloaded_bytes = ?3, status = ?4
             WHERE download_id = ?1 AND segment_index = ?2",
            params![download_id, segment_index as i64, downloaded_bytes as i64, status],
        )?;
        Ok(())
    }

    pub fn delete_download(&self, id: &str) -> DbResult<()> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute("DELETE FROM downloads WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn reset_interrupted_downloads(&self) -> DbResult<()> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "UPDATE downloads SET status = 'paused' WHERE status IN ('downloading', 'merging')",
            [],
        )?;
        conn.execute(
            "UPDATE segments SET status = 'paused' WHERE status = 'active'",
            [],
        )?;
        Ok(())
    }

    pub fn load_settings(&self) -> DbResult<AppSettings> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let val: Option<String> = conn
            .query_row(
                "SELECT value FROM kv_store WHERE key = 'app_settings'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(json) = val {
            if let Ok(settings) = serde_json::from_str::<AppSettings>(&json) {
                return Ok(settings);
            }
        }
        let defaults = AppSettings::default();
        drop(conn);
        self.save_settings(&defaults)?;
        Ok(defaults)
    }

    pub fn save_settings(&self, settings: &AppSettings) -> DbResult<()> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let json = serde_json::to_string(settings)?;
        conn.execute(
            "INSERT INTO kv_store (key, value) VALUES ('app_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )?;
        Ok(())
    }

    pub fn load_queue_config(&self) -> DbResult<QueueConfig> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let val: Option<String> = conn
            .query_row(
                "SELECT value FROM kv_store WHERE key = 'queue_config'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(json) = val {
            if let Ok(cfg) = serde_json::from_str::<QueueConfig>(&json) {
                return Ok(cfg);
            }
        }
        let defaults = QueueConfig::default();
        drop(conn);
        self.save_queue_config(&defaults)?;
        Ok(defaults)
    }

    pub fn save_queue_config(&self, cfg: &QueueConfig) -> DbResult<()> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let json = serde_json::to_string(cfg)?;
        conn.execute(
            "INSERT INTO kv_store (key, value) VALUES ('queue_config', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )?;
        Ok(())
    }

    fn load_segments_inner(conn: &Connection, download_id: &str) -> DbResult<Vec<SegmentState>> {
        let mut stmt = conn.prepare(
            "SELECT id, download_id, segment_index, start_byte, end_byte, downloaded_bytes, status
             FROM segments WHERE download_id = ?1 ORDER BY segment_index ASC",
        )?;
        let rows = stmt.query_map(params![download_id], |row| {
            Ok(SegmentState {
                id: row.get(0)?,
                download_id: row.get(1)?,
                segment_index: row.get::<_, i64>(2)? as u32,
                start_byte: row.get::<_, i64>(3)? as u64,
                end_byte: row.get::<_, i64>(4)? as u64,
                downloaded_bytes: row.get::<_, i64>(5)? as u64,
                status: row.get(6)?,
            })
        })?;
        let mut segs = Vec::new();
        for r in rows {
            segs.push(r?);
        }
        Ok(segs)
    }

    fn row_to_task(row: &rusqlite::Row<'_>) -> rusqlite::Result<DownloadTask> {
        let category_str: String = row.get(5)?;
        let status_str: String = row.get(6)?;
        let headers_json: String = row.get(13)?;
        let headers: DownloadHeaders = serde_json::from_str(&headers_json).unwrap_or_default();

        Ok(DownloadTask {
            id: row.get(0)?,
            url: row.get(1)?,
            filename: row.get(2)?,
            save_dir: row.get(3)?,
            file_path: row.get(4)?,
            category: Category::from_str(&category_str),
            status: DownloadStatus::from_str(&status_str),
            total_bytes: row.get::<_, i64>(7)? as u64,
            downloaded_bytes: row.get::<_, i64>(8)? as u64,
            speed_bps: 0,
            eta_seconds: None,
            segments_count: row.get::<_, i64>(9)? as u32,
            accept_ranges: row.get::<_, i64>(10)? != 0,
            etag: row.get(11)?,
            mime_type: row.get(12)?,
            headers,
            speed_limit_bps: row.get::<_, i64>(14)? as u64,
            error_message: row.get(15)?,
            is_media_task: row.get::<_, i64>(16)? != 0,
            created_at: row.get(17)?,
            completed_at: row.get(18)?,
            segments: Vec::new(),
        })
    }
}
