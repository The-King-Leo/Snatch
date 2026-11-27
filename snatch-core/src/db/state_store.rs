use rusqlite::{params, Connection, Result};
use std::sync::Mutex;

#[derive(Debug, Clone)]
pub struct DownloadRecord {
    pub id: String,
    pub url: String,
    pub save_path: String,
    pub total_bytes: u64,
    pub status: String, // "queued" | "downloading" | "paused" | "completed" | "failed"
    pub speed_limit_bps: u64,
}

#[derive(Debug, Clone)]
pub struct ChunkRecord {
    pub chunk_id: u32,
    pub start_byte: u64,
    pub end_byte: u64,
    pub current_byte: u64,
}

pub struct StateStore {
    conn: Mutex<Connection>,
}

impl StateStore {
    pub fn open(db_path: &str) -> Result<Self> {
        let conn = Connection::open(db_path)?;
        // Enable Write-Ahead Logging (WAL) for crash safety & high concurrency
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;

            CREATE TABLE IF NOT EXISTS downloads (
                id TEXT PRIMARY KEY,
                url TEXT NOT NULL,
                save_path TEXT NOT NULL,
                total_bytes INTEGER NOT NULL,
                status TEXT NOT NULL,
                speed_limit_bps INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS chunks (
                download_id TEXT NOT NULL,
                chunk_id INTEGER NOT NULL,
                start_byte INTEGER NOT NULL,
                end_byte INTEGER NOT NULL,
                current_byte INTEGER NOT NULL,
                PRIMARY KEY (download_id, chunk_id),
                FOREIGN KEY (download_id) REFERENCES downloads(id) ON DELETE CASCADE
            );
            ",
        )?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn upsert_download(&self, rec: &DownloadRecord) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO downloads (id, url, save_path, total_bytes, status, speed_limit_bps)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET
               url = excluded.url,
               status = excluded.status,
               total_bytes = excluded.total_bytes,
               speed_limit_bps = excluded.speed_limit_bps",
            params![
                rec.id,
                rec.url,
                rec.save_path,
                rec.total_bytes as i64,
                rec.status,
                rec.speed_limit_bps as i64
            ],
        )?;
        Ok(())
    }

    /// Used when an expired link gets refreshed without losing downloaded chunks!
    pub fn update_download_url(&self, id: &str, new_url: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE downloads SET url = ?1 WHERE id = ?2",
            params![new_url, id],
        )?;
        Ok(())
    }

    /// Atomically commit all active chunk byte offsets in a single SQLite transaction
    pub fn save_chunks_atomic(&self, download_id: &str, chunks: &[ChunkRecord]) -> Result<()> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM chunks WHERE download_id = ?1", params![download_id])?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO chunks (download_id, chunk_id, start_byte, end_byte, current_byte)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for c in chunks {
                stmt.execute(params![
                    download_id,
                    c.chunk_id,
                    c.start_byte as i64,
                    c.end_byte as i64,
                    c.current_byte as i64
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn load_chunks(&self, download_id: &str) -> Result<Vec<ChunkRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT chunk_id, start_byte, end_byte, current_byte
             FROM chunks WHERE download_id = ?1 ORDER BY chunk_id ASC",
        )?;
        let rows = stmt.query_map(params![download_id], |r| {
            Ok(ChunkRecord {
                chunk_id: r.get(0)?,
                start_byte: r.get::<_, i64>(1)? as u64,
                end_byte: r.get::<_, i64>(2)? as u64,
                current_byte: r.get::<_, i64>(3)? as u64,
            })
        })?;
        rows.collect()
    }
}