use crate::db::ChunkRecord;
use std::sync::Mutex;

const MIN_STEALABLE_BYTES: u64 = 1024 * 1024; // 1 MB threshold

#[derive(Debug, Clone)]
pub struct ActiveChunk {
    pub chunk_id: u32,
    pub start_byte: u64,
    pub end_byte: u64,     // Inclusive end byte
    pub current_byte: u64, // Next byte to download
    pub active: bool,
}

impl ActiveChunk {
    pub fn remaining(&self) -> u64 {
        if self.current_byte > self.end_byte {
            0
        } else {
            (self.end_byte - self.current_byte) + 1
        }
    }
}

pub struct TailStealer {
    chunks: Mutex<Vec<ActiveChunk>>,
    next_id: Mutex<u32>,
}

impl TailStealer {
    pub fn from_initial_split(total_bytes: u64, worker_count: u32) -> Self {
        let count = worker_count.clamp(1, 32) as u64;
        let part_size = (total_bytes / count).max(1);
        let mut chunks = Vec::new();

        for i in 0..count {
            let start = i * part_size;
            if start >= total_bytes {
                break;
            }
            let end = if i == count - 1 {
                total_bytes - 1
            } else {
                ((i + 1) * part_size - 1).min(total_bytes - 1)
            };
            chunks.push(ActiveChunk {
                chunk_id: i as u32,
                start_byte: start,
                end_byte: end,
                current_byte: start,
                active: false,
            });
        }

        let next = chunks.len() as u32;
        Self {
            chunks: Mutex::new(chunks),
            next_id: Mutex::new(next),
        }
    }

    pub fn from_saved(saved: Vec<ChunkRecord>) -> Self {
        let next = saved.iter().map(|c| c.chunk_id).max().unwrap_or(0) + 1;
        let chunks = saved
            .into_iter()
            .map(|c| ActiveChunk {
                chunk_id: c.chunk_id,
                start_byte: c.start_byte,
                end_byte: c.end_byte,
                current_byte: c.current_byte,
                active: false,
            })
            .collect();
        Self {
            chunks: Mutex::new(chunks),
            next_id: Mutex::new(next),
        }
    }

    /// Claim an unclaimed chunk, OR dynamically bisect the slowest active chunk!
    pub fn claim_or_steal(&self) -> Option<ActiveChunk> {
        let mut chunks = self.chunks.lock().unwrap();

        // 1. First pick any idle chunk that still has bytes remaining
        if let Some(c) = chunks.iter_mut().find(|c| !c.active && c.remaining() > 0) {
            c.active = true;
            return Some(c.clone());
        }

        // 2. Dynamic Tail-Stealing: find active chunk with the largest remaining tail
        let victim_idx = chunks
            .iter()
            .enumerate()
            .filter(|(_, c)| c.active && c.remaining() >= MIN_STEALABLE_BYTES * 2)
            .max_by_key(|(_, c)| c.remaining())
            .map(|(idx, _)| idx)?;

        let victim = &mut chunks[victim_idx];
        let rem = victim.remaining();
        let midpoint = victim.current_byte + (rem / 2);

        let stolen_start = midpoint;
        let stolen_end = victim.end_byte;
        victim.end_byte = midpoint - 1; // Shrink slow worker's boundary!

        let mut id_guard = self.next_id.lock().unwrap();
        let new_id = *id_guard;
        *id_guard += 1;

        let stolen = ActiveChunk {
            chunk_id: new_id,
            start_byte: stolen_start,
            end_byte: stolen_end,
            current_byte: stolen_start,
            active: true,
        };
        chunks.push(stolen.clone());
        Some(stolen)
    }

    /// Update worker progress and return the chunk's latest end_byte (in case another thread stole our tail!)
    pub fn advance_and_get_end(&self, chunk_id: u32, written: u64) -> Option<u64> {
        let mut chunks = self.chunks.lock().unwrap();
        let c = chunks.iter_mut().find(|c| c.chunk_id == chunk_id)?;
        c.current_byte += written;
        Some(c.end_byte)
    }

    pub fn release(&self, chunk_id: u32) {
        let mut chunks = self.chunks.lock().unwrap();
        if let Some(c) = chunks.iter_mut().find(|c| c.chunk_id == chunk_id) {
            c.active = false;
        }
    }

    pub fn snapshot(&self) -> (u64, Vec<ChunkRecord>) {
        let chunks = self.chunks.lock().unwrap();
        let mut downloaded = 0u64;
        let mut records = Vec::with_capacity(chunks.len());
        for c in chunks.iter() {
            downloaded += c.current_byte.saturating_sub(c.start_byte);
            records.push(ChunkRecord {
                chunk_id: c.chunk_id,
                start_byte: c.start_byte,
                end_byte: c.end_byte,
                current_byte: c.current_byte,
            });
        }
        (downloaded, records)
    }
}