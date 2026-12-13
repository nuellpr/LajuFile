//! SQLite persistence for downloads and their segments.

pub mod model;

pub use model::*;

use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};
use std::path::Path;
use std::time::Duration;

#[inline]
fn to_sql_i64(value: u64) -> i64 {
    value.min(i64::MAX as u64) as i64
}

fn same_cookie_origin(old_raw: &str, new_raw: &str) -> bool {
    let (Ok(old_u), Ok(new_u)) = (url::Url::parse(old_raw), url::Url::parse(new_raw)) else {
        return false;
    };
    if !matches!(old_u.scheme(), "http" | "https") || !matches!(new_u.scheme(), "http" | "https") {
        return false;
    }
    if old_u.scheme() == "https" && new_u.scheme() != "https" {
        return false;
    }
    if old_u.port_or_known_default() != new_u.port_or_known_default() {
        return false;
    }
    matches!(
        (old_u.host_str(), new_u.host_str()),
        (Some(a), Some(b)) if a.eq_ignore_ascii_case(b)
    )
}

const SCHEMA_V1: &str = include_str!("schema_v1.sql");

const DOWNLOAD_COLUMNS: &str = "id, url, final_url, file_name, save_path, temp_path, size, \
downloaded, status, category, kind, video_format, connections, ranged, etag, last_modified, \
cookie_enc, referrer, user_agent, error, queue_order, created_at, completed_at, \
speed_limit_kbps, expected_sha256, checksum_status";

const SCHEMA_V2: &str = "ALTER TABLE downloads ADD COLUMN kind TEXT NOT NULL DEFAULT 'http';
ALTER TABLE downloads ADD COLUMN video_format TEXT;";

const SCHEMA_V3: &str =
    "ALTER TABLE downloads ADD COLUMN speed_limit_kbps INTEGER NOT NULL DEFAULT 0;
ALTER TABLE downloads ADD COLUMN expected_sha256 TEXT;
ALTER TABLE downloads ADD COLUMN checksum_status TEXT;";

const SCHEMA_V4: &str = "CREATE INDEX IF NOT EXISTS idx_downloads_url ON downloads(url);
CREATE INDEX IF NOT EXISTS idx_downloads_queue_order ON downloads(queue_order, id);";

pub struct Store {
    conn: Connection,
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("download {0} not found")]
    NotFound(i64),
    #[error("unsupported schema version {0}")]
    UnsupportedSchema(i32),
    #[error("invalid status in DB: {0}")]
    InvalidStatus(String),
    #[error("invalid category in DB: {0}")]
    InvalidCategory(String),
}

impl StoreError {
    pub fn is_corrupt(&self) -> bool {
        matches!(
            self,
            StoreError::Sqlite(err)
                if matches!(
                    err.sqlite_error_code(),
                    Some(rusqlite::ErrorCode::DatabaseCorrupt | rusqlite::ErrorCode::NotADatabase)
                )
        )
    }
}

impl Store {
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        if let Some(parent) = path.parent() {
            crate::paths::ensure_private_dir(parent)?;
        }
        let mut conn = Connection::open(path)?;
        Self::configure(&conn)?;
        conn.query_row("PRAGMA journal_mode=WAL", [], |row| row.get::<_, String>(0))?;
        // Safe in WAL mode against app crashes while avoiding per-commit fsync stalls.
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        Self::migrate(&mut conn)?;
        Ok(Self { conn })
    }

    pub fn open_in_memory() -> Result<Self, StoreError> {
        let mut conn = Connection::open_in_memory()?;
        Self::configure(&conn)?;
        Self::migrate(&mut conn)?;
        Ok(Self { conn })
    }

    fn configure(conn: &Connection) -> Result<(), StoreError> {
        conn.pragma_update(None, "foreign_keys", true)?;
        conn.pragma_update(None, "cache_size", -512)?;
        conn.pragma_update(None, "journal_size_limit", 1_048_576_i64)?;
        conn.busy_timeout(Duration::from_secs(5))?;
        Ok(())
    }

    fn migrate(conn: &mut Connection) -> Result<(), StoreError> {
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let version: i32 = tx.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        match version {
            0 => {
                tx.execute_batch(SCHEMA_V1)?;
                tx.execute_batch(SCHEMA_V2)?;
                tx.execute_batch(SCHEMA_V3)?;
                tx.execute_batch(SCHEMA_V4)?;
                tx.pragma_update(None, "user_version", 4)?;
                tx.commit()?;
                Ok(())
            }
            1 => {
                tx.execute_batch(SCHEMA_V2)?;
                tx.execute_batch(SCHEMA_V3)?;
                tx.execute_batch(SCHEMA_V4)?;
                tx.pragma_update(None, "user_version", 4)?;
                tx.commit()?;
                Ok(())
            }
            2 => {
                tx.execute_batch(SCHEMA_V3)?;
                tx.execute_batch(SCHEMA_V4)?;
                tx.pragma_update(None, "user_version", 4)?;
                tx.commit()?;
                Ok(())
            }
            3 => {
                tx.execute_batch(SCHEMA_V4)?;
                tx.pragma_update(None, "user_version", 4)?;
                tx.commit()?;
                Ok(())
            }
            4 => Ok(()),
            other => Err(StoreError::UnsupportedSchema(other)),
        }
    }

    pub fn insert_download(&mut self, new: &NewDownload) -> Result<i64, StoreError> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO downloads (
                url, final_url, file_name, save_path, temp_path, size, status, category,
                kind, video_format, connections, ranged, etag, last_modified, cookie_enc,
                referrer, user_agent, queue_order, created_at, speed_limit_kbps, expected_sha256
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)",
            params![
                new.url,
                new.final_url,
                new.file_name,
                new.save_path.to_string_lossy(),
                new.temp_path.to_string_lossy(),
                new.size.map(to_sql_i64),
                new.status.as_str(),
                new.category.as_str(),
                new.kind,
                new.video_format,
                new.connections as i64,
                new.ranged as i64,
                new.etag,
                new.last_modified,
                new.cookie_enc,
                new.referrer,
                new.user_agent,
                new.queue_order,
                new.created_at,
                to_sql_i64(new.speed_limit_kbps),
                new.expected_sha256,
            ],
        )?;
        let id = tx.last_insert_rowid();

        for segment in &new.segments {
            tx.execute(
                "INSERT INTO segments (download_id, idx, start, end, done)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    id,
                    segment.idx as i64,
                    to_sql_i64(segment.start),
                    to_sql_i64(segment.end),
                    to_sql_i64(segment.done),
                ],
            )?;
        }

        tx.commit()?;
        Ok(id)
    }

    pub fn get_download(&self, id: i64) -> Result<Download, StoreError> {
        let sql = format!("SELECT {DOWNLOAD_COLUMNS} FROM downloads WHERE id = ?1");
        match self
            .conn
            .query_row(&sql, [id], |row| Ok(row_to_download(row)))
        {
            Ok(Ok(download)) => Ok(download),
            Ok(Err(error)) => Err(error),
            Err(rusqlite::Error::QueryReturnedNoRows) => Err(StoreError::NotFound(id)),
            Err(error) => Err(error.into()),
        }
    }

    pub fn list_downloads(&self) -> Result<Vec<Download>, StoreError> {
        let sql = format!("SELECT {DOWNLOAD_COLUMNS} FROM downloads ORDER BY queue_order, id");
        let mut stmt = self.conn.prepare(&sql)?;
        let mut rows = stmt.query([])?;
        let mut downloads = Vec::new();
        while let Some(row) = rows.next()? {
            downloads.push(row_to_download(row)?);
        }
        Ok(downloads)
    }

    pub fn active_by_url(&self, url: &str) -> Result<Option<Download>, StoreError> {
        let sql = format!(
            "SELECT {DOWNLOAD_COLUMNS} FROM downloads
             WHERE url = ?1 AND status IN ('queued', 'downloading', 'paused')
             ORDER BY id DESC LIMIT 1"
        );
        let result = self
            .conn
            .query_row(&sql, [url], |row| Ok(row_to_download(row)))
            .optional()?;
        match result {
            Some(Ok(download)) => Ok(Some(download)),
            Some(Err(error)) => Err(error),
            None => Ok(None),
        }
    }

    pub fn next_queue_order(&self) -> Result<i64, StoreError> {
        Ok(self.conn.query_row(
            "SELECT COALESCE(MAX(queue_order), 0) + 1 FROM downloads",
            [],
            |row| row.get(0),
        )?)
    }

    pub fn update_status(
        &mut self,
        id: i64,
        status: DownloadStatus,
        error: Option<&str>,
    ) -> Result<(), StoreError> {
        let changed = self.conn.execute(
            "UPDATE downloads SET status = ?1, error = ?2 WHERE id = ?3",
            params![status.as_str(), error, id],
        )?;
        if changed == 0 {
            return Err(StoreError::NotFound(id));
        }
        Ok(())
    }

    pub fn update_progress(
        &mut self,
        id: i64,
        segment_idx: u32,
        done: u64,
    ) -> Result<u64, StoreError> {
        let tx = self.conn.transaction()?;
        let changed = tx.execute(
            "UPDATE segments SET done = ?1 WHERE download_id = ?2 AND idx = ?3",
            params![to_sql_i64(done), id, segment_idx as i64],
        )?;
        if changed == 0 {
            return Err(StoreError::NotFound(id));
        }
        let total: i64 = tx.query_row(
            "SELECT COALESCE(SUM(done), 0) FROM segments WHERE download_id = ?1",
            [id],
            |row| row.get(0),
        )?;
        let changed = tx.execute(
            "UPDATE downloads SET downloaded = ?1 WHERE id = ?2",
            params![total, id],
        )?;
        if changed == 0 {
            return Err(StoreError::NotFound(id));
        }
        tx.commit()?;
        Ok(total.max(0) as u64)
    }

    pub fn update_progress_batch(
        &mut self,
        id: i64,
        updates: &[(u32, u64)],
    ) -> Result<u64, StoreError> {
        let tx = self.conn.transaction()?;
        for (segment_idx, done) in updates {
            let changed = tx.execute(
                "UPDATE segments SET done = ?1 WHERE download_id = ?2 AND idx = ?3",
                params![to_sql_i64(*done), id, *segment_idx as i64],
            )?;
            if changed == 0 {
                return Err(StoreError::NotFound(id));
            }
        }
        let total: i64 = tx.query_row(
            "SELECT COALESCE(SUM(done), 0) FROM segments WHERE download_id = ?1",
            [id],
            |row| row.get(0),
        )?;
        let changed = tx.execute(
            "UPDATE downloads SET downloaded = ?1 WHERE id = ?2",
            params![total, id],
        )?;
        if changed == 0 {
            return Err(StoreError::NotFound(id));
        }
        tx.commit()?;
        Ok(total.max(0) as u64)
    }

    pub fn replace_segments(
        &mut self,
        id: i64,
        segments: &[Segment],
        connections: u32,
        ranged: bool,
    ) -> Result<u64, StoreError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let exists: i64 = tx.query_row(
            "SELECT COUNT(*) FROM downloads WHERE id = ?1",
            [id],
            |row| row.get(0),
        )?;
        if exists == 0 {
            return Err(StoreError::NotFound(id));
        }
        tx.execute("DELETE FROM segments WHERE download_id = ?1", [id])?;
        let mut total = 0u64;
        {
            let mut insert = tx.prepare(
                "INSERT INTO segments (download_id, idx, start, end, done)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for segment in segments {
                insert.execute(params![
                    id,
                    segment.idx as i64,
                    to_sql_i64(segment.start),
                    to_sql_i64(segment.end),
                    to_sql_i64(segment.done)
                ])?;
                total = total.saturating_add(segment.done);
            }
        }
        let changed = tx.execute(
            "UPDATE downloads SET connections = ?1, ranged = ?2, downloaded = ?3
             WHERE id = ?4",
            params![connections as i64, ranged as i64, to_sql_i64(total), id],
        )?;
        if changed == 0 {
            return Err(StoreError::NotFound(id));
        }
        tx.commit()?;
        Ok(total)
    }

    /// Resets segments and stale HTTP size/validators when falling back to single-stream.
    pub fn reset_for_fallback(&mut self, id: i64) -> Result<(), StoreError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let exists: i64 = tx.query_row(
            "SELECT COUNT(*) FROM downloads WHERE id = ?1",
            [id],
            |row| row.get(0),
        )?;
        if exists == 0 {
            return Err(StoreError::NotFound(id));
        }
        tx.execute("DELETE FROM segments WHERE download_id = ?1", [id])?;
        tx.execute(
            "INSERT INTO segments (download_id, idx, start, end, done)
             VALUES (?1, 0, 0, 0, 0)",
            [id],
        )?;
        tx.execute(
            "UPDATE downloads
             SET connections = 1, ranged = 0, downloaded = 0,
                 size = NULL, etag = NULL, last_modified = NULL, final_url = NULL, error = NULL
             WHERE id = ?1",
            [id],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Moves a download ahead of every other row in queue order.
    pub fn move_to_top(&mut self, id: i64) -> Result<(), StoreError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let top: i64 = tx.query_row(
            "SELECT COALESCE(MIN(queue_order), 1) - 1 FROM downloads",
            [],
            |row| row.get(0),
        )?;
        let changed = tx.execute(
            "UPDATE downloads SET queue_order = ?1 WHERE id = ?2",
            params![top, id],
        )?;
        if changed == 0 {
            return Err(StoreError::NotFound(id));
        }
        tx.commit()?;
        Ok(())
    }

    pub fn update_speed_limit(&mut self, id: i64, kbps: u64) -> Result<(), StoreError> {
        let changed = self.conn.execute(
            "UPDATE downloads SET speed_limit_kbps = ?1 WHERE id = ?2",
            params![to_sql_i64(kbps), id],
        )?;
        if changed == 0 {
            return Err(StoreError::NotFound(id));
        }
        Ok(())
    }

    pub fn update_checksum_result(
        &mut self,
        id: i64,
        checksum_status: &str,
        error: Option<&str>,
    ) -> Result<(), StoreError> {
        let changed = if let Some(err) = error {
            self.conn.execute(
                "UPDATE downloads SET checksum_status = ?1, status = 'error', error = ?2 WHERE id = ?3",
                params![checksum_status, err, id],
            )?
        } else {
            self.conn.execute(
                "UPDATE downloads SET checksum_status = ?1 WHERE id = ?2",
                params![checksum_status, id],
            )?
        };
        if changed == 0 {
            return Err(StoreError::NotFound(id));
        }
        Ok(())
    }

    /// Replaces the segment layout after dynamic segment splitting while preserving `ranged`.
    pub fn upsert_segments(&mut self, id: i64, segments: &[Segment]) -> Result<u64, StoreError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let exists: i64 = tx.query_row(
            "SELECT COUNT(*) FROM downloads WHERE id = ?1",
            [id],
            |row| row.get(0),
        )?;
        if exists == 0 {
            return Err(StoreError::NotFound(id));
        }
        tx.execute("DELETE FROM segments WHERE download_id = ?1", [id])?;
        let mut total = 0u64;
        {
            let mut insert = tx.prepare(
                "INSERT INTO segments (download_id, idx, start, end, done)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for segment in segments {
                insert.execute(params![
                    id,
                    segment.idx as i64,
                    to_sql_i64(segment.start),
                    to_sql_i64(segment.end),
                    to_sql_i64(segment.done)
                ])?;
                total = total.saturating_add(segment.done);
            }
        }
        tx.execute(
            "UPDATE downloads SET downloaded = ?1 WHERE id = ?2",
            params![to_sql_i64(total), id],
        )?;
        tx.commit()?;
        Ok(total)
    }

    /// Fills in a size discovered after the row was created (HTTP probe).
    pub fn set_size(&mut self, id: i64, size: u64) -> Result<(), StoreError> {
        self.conn.execute(
            "UPDATE downloads SET size = ?1 WHERE id = ?2 AND size IS NULL",
            params![to_sql_i64(size), id],
        )?;
        Ok(())
    }

    /// Updates estimated total size for a video job as yt-dlp switches streams.
    pub fn set_video_size(&mut self, id: i64, size: u64) -> Result<(), StoreError> {
        self.conn.execute(
            "UPDATE downloads SET size = ?1 WHERE id = ?2 AND kind = 'video'",
            params![to_sql_i64(size), id],
        )?;
        Ok(())
    }

    pub fn mark_done(&mut self, id: i64, completed_at: i64) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        let changed = tx.execute(
            "UPDATE downloads
             SET status = 'done', completed_at = ?1,
                 downloaded = COALESCE(size, downloaded), error = NULL
             WHERE id = ?2",
            params![completed_at, id],
        )?;
        if changed == 0 {
            return Err(StoreError::NotFound(id));
        }
        tx.execute(
            "UPDATE segments
             SET done = CASE
                 WHEN end > start THEN (end - start + 1)
                 WHEN end = start AND (SELECT size FROM downloads WHERE id = download_id) = 1 THEN 1
                 ELSE done
             END
             WHERE download_id = ?1",
            params![id],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Completes a video download using the actual merged file size on disk.
    pub fn mark_video_done(
        &mut self,
        id: i64,
        actual_bytes: Option<u64>,
        completed_at: i64,
    ) -> Result<(), StoreError> {
        let Some(bytes) = actual_bytes.filter(|b| *b > 0) else {
            return self.mark_done(id, completed_at);
        };
        let tx = self.conn.transaction()?;
        let sql_bytes = to_sql_i64(bytes);
        let changed = tx.execute(
            "UPDATE downloads
             SET status = 'done', completed_at = ?1,
                 size = ?2, downloaded = ?2, error = NULL
             WHERE id = ?3",
            params![completed_at, sql_bytes, id],
        )?;
        if changed == 0 {
            return Err(StoreError::NotFound(id));
        }
        tx.execute(
            "UPDATE segments SET done = ?1 WHERE download_id = ?2 AND idx = 0",
            params![sql_bytes, id],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn update_url(&mut self, id: i64, url: &str) -> Result<(), StoreError> {
        let old_url: Option<String> = self
            .conn
            .query_row("SELECT url FROM downloads WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .optional()?;
        let Some(old_url) = old_url else {
            return Err(StoreError::NotFound(id));
        };
        if same_cookie_origin(&old_url, url) {
            self.conn.execute(
                "UPDATE downloads
                 SET url = ?1, final_url = NULL, etag = NULL, last_modified = NULL, error = NULL
                 WHERE id = ?2",
                params![url, id],
            )?;
        } else {
            // Strip bound session cookies and referrer when switching host or downgrading HTTPS.
            self.conn.execute(
                "UPDATE downloads
                 SET url = ?1, final_url = NULL, etag = NULL, last_modified = NULL, error = NULL,
                     cookie_enc = NULL, referrer = NULL
                 WHERE id = ?2",
                params![url, id],
            )?;
        }
        Ok(())
    }

    pub fn update_download_source(
        &mut self,
        id: i64,
        url: &str,
        cookie_enc: Option<&[u8]>,
        referrer: Option<&str>,
        user_agent: Option<&str>,
    ) -> Result<(), StoreError> {
        let changed = self.conn.execute(
            "UPDATE downloads
             SET url = ?1, final_url = NULL, etag = NULL, last_modified = NULL, error = NULL,
                 cookie_enc = ?2, referrer = ?3, user_agent = ?4
             WHERE id = ?5",
            params![url, cookie_enc, referrer, user_agent, id],
        )?;
        if changed == 0 {
            return Err(StoreError::NotFound(id));
        }
        Ok(())
    }

    pub fn update_location(
        &mut self,
        id: i64,
        file_name: &str,
        save_path: &Path,
        temp_path: &Path,
    ) -> Result<(), StoreError> {
        let changed = self.conn.execute(
            "UPDATE downloads
             SET file_name = ?1, save_path = ?2, temp_path = ?3
             WHERE id = ?4",
            params![
                file_name,
                save_path.to_string_lossy().as_ref(),
                temp_path.to_string_lossy().as_ref(),
                id
            ],
        )?;
        if changed == 0 {
            return Err(StoreError::NotFound(id));
        }
        Ok(())
    }

    pub fn delete_download(&mut self, id: i64) -> Result<(), StoreError> {
        let changed = self
            .conn
            .execute("DELETE FROM downloads WHERE id = ?1", [id])?;
        if changed == 0 {
            return Err(StoreError::NotFound(id));
        }
        Ok(())
    }

    pub fn segments(&self, download_id: i64) -> Result<Vec<Segment>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT idx, start, end, done FROM segments
             WHERE download_id = ?1 ORDER BY idx",
        )?;
        let mut rows = stmt.query([download_id])?;
        let mut segments = Vec::new();
        while let Some(row) = rows.next()? {
            segments.push(Segment {
                idx: row.get::<_, i64>(0)?.max(0) as u32,
                start: row.get::<_, i64>(1)?.max(0) as u64,
                end: row.get::<_, i64>(2)?.max(0) as u64,
                done: row.get::<_, i64>(3)?.max(0) as u64,
            });
        }
        Ok(segments)
    }

    pub fn all_segments(&self) -> Result<std::collections::HashMap<i64, Vec<Segment>>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT download_id, idx, start, end, done FROM segments
             ORDER BY download_id, idx",
        )?;
        let mut rows = stmt.query([])?;
        let mut grouped: std::collections::HashMap<i64, Vec<Segment>> =
            std::collections::HashMap::new();
        while let Some(row) = rows.next()? {
            let download_id: i64 = row.get(0)?;
            grouped.entry(download_id).or_default().push(Segment {
                idx: row.get::<_, i64>(1)?.max(0) as u32,
                start: row.get::<_, i64>(2)?.max(0) as u64,
                end: row.get::<_, i64>(3)?.max(0) as u64,
                done: row.get::<_, i64>(4)?.max(0) as u64,
            });
        }
        Ok(grouped)
    }
}

fn row_to_download(row: &Row<'_>) -> Result<Download, StoreError> {
    Ok(Download {
        id: row.get(0)?,
        url: row.get(1)?,
        final_url: row.get(2)?,
        file_name: row.get(3)?,
        save_path: Path::new(&row.get::<_, String>(4)?).to_path_buf(),
        temp_path: Path::new(&row.get::<_, String>(5)?).to_path_buf(),
        size: row
            .get::<_, Option<i64>>(6)?
            .map(|value| value.max(0) as u64),
        downloaded: row.get::<_, i64>(7)?.max(0) as u64,
        status: DownloadStatus::from_db(&row.get::<_, String>(8)?)?,
        category: Category::from_db(&row.get::<_, String>(9)?)?,
        kind: row.get(10)?,
        video_format: row.get(11)?,
        connections: row.get::<_, i64>(12)?.max(0) as u32,
        ranged: row.get::<_, i64>(13)? != 0,
        etag: row.get(14)?,
        last_modified: row.get(15)?,
        cookie_enc: row.get(16)?,
        referrer: row.get(17)?,
        user_agent: row.get(18)?,
        error: row.get(19)?,
        queue_order: row.get(20)?,
        created_at: row.get(21)?,
        completed_at: row.get(22)?,
        speed_limit_kbps: row.get::<_, i64>(23)?.max(0) as u64,
        expected_sha256: row.get(24)?,
        checksum_status: row.get(25)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v1_database_upgrades_to_video_columns() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v1.db");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(SCHEMA_V1).unwrap();
            conn.pragma_update(None, "user_version", 1).unwrap();
            conn.execute(
                "INSERT INTO downloads (url, file_name, save_path, temp_path, status, category, connections, queue_order, created_at)
                 VALUES ('https://example.com/a.bin', 'a.bin', 'C:/a.bin', 'C:/a.bin.lajufile', 'done', 'other', 1, 1, 0)",
                [],
            )
            .unwrap();
        }

        let store = Store::open(&path).unwrap();
        let rows = store.list_downloads().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].kind, "http");
        assert_eq!(rows[0].video_format, None);
        assert_eq!(rows[0].speed_limit_kbps, 0);
        assert_eq!(rows[0].expected_sha256, None);
        assert_eq!(rows[0].checksum_status, None);
    }

    #[test]
    fn all_segments_groups_by_download_id() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(&dir.path().join("seg.db")).unwrap();
        let make = |name: &str, segs: Vec<Segment>| NewDownload {
            url: format!("https://example.com/{name}"),
            final_url: None,
            file_name: name.to_string(),
            save_path: dir.path().join(name),
            temp_path: dir.path().join(format!("{name}.lajufile")),
            size: Some(200),
            status: DownloadStatus::Queued,
            category: Category::Other,
            kind: "http".to_string(),
            video_format: None,
            connections: segs.len() as u32,
            ranged: true,
            etag: None,
            last_modified: None,
            cookie_enc: None,
            referrer: None,
            user_agent: None,
            queue_order: 1,
            created_at: 0,
            speed_limit_kbps: 0,
            expected_sha256: None,
            segments: segs,
        };
        let id1 = store
            .insert_download(&make(
                "a.bin",
                vec![
                    Segment {
                        idx: 0,
                        start: 0,
                        end: 99,
                        done: 10,
                    },
                    Segment {
                        idx: 1,
                        start: 100,
                        end: 199,
                        done: 20,
                    },
                ],
            ))
            .unwrap();
        let id2 = store
            .insert_download(&make(
                "b.bin",
                vec![Segment {
                    idx: 0,
                    start: 0,
                    end: 199,
                    done: 5,
                }],
            ))
            .unwrap();

        let all = store.all_segments().unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[&id1].len(), 2);
        assert_eq!(all[&id1][1].done, 20);
        assert_eq!(all[&id2].len(), 1);
        assert_eq!(all[&id2][0].done, 5);
    }

    #[test]
    fn schema_v4_creates_url_and_queue_order_indexes() {
        let store = Store::open_in_memory().unwrap();
        let version: i32 = store
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, 4);

        let mut stmt = store
            .conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'index'")
            .unwrap();
        let indexes: Vec<String> = stmt
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert!(indexes.iter().any(|n| n == "idx_downloads_url"));
        assert!(indexes.iter().any(|n| n == "idx_downloads_queue_order"));
    }
}
