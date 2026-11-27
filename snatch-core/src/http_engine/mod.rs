pub mod sparse_writer;
pub mod tail_stealer;
pub mod throttle;

use crate::config::ProxyConfig;
use crate::db::{DownloadRecord, StateStore};
use crate::http_engine::sparse_writer::SparseWriter;
use crate::http_engine::tail_stealer::TailStealer;
use crate::http_engine::throttle::BandwidthThrottle;
use futures_util::StreamExt;
use reqwest::header::{ACCEPT_RANGES, CONTENT_LENGTH, RANGE};
use reqwest::{Client, Proxy};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub fn build_http_client(proxy_cfg: &ProxyConfig) -> Result<Client, reqwest::Error> {
    let mut builder = Client::builder()
        .user_agent("Snatch/1.0")
        .pool_max_idle_per_host(32);

    if let Some(ref proxy_url) = proxy_cfg.url {
        if !proxy_url.is_empty() {
            let mut p = Proxy::all(proxy_url)?;
            if let (Some(u), Some(pw)) = (&proxy_cfg.username, &proxy_cfg.password) {
                p = p.basic_auth(u, pw);
            }
            builder = builder.proxy(p);
        }
    }
    builder.build()
}

pub struct DownloadProgress {
    pub download_id: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub speed_bps: u64,
    pub active_workers: u32,
}

pub async fn run_http_download<F>(
    client: Client,
    store: Arc<StateStore>,
    download_id: String,
    url: String,
    save_path: String,
    max_workers: u32,
    global_throttle: BandwidthThrottle,
    task_throttle: BandwidthThrottle,
    cancel_flag: Arc<AtomicBool>,
    on_progress: F,
) -> Result<(), String>
where
    F: Fn(DownloadProgress) + Send + Sync + 'static,
{
    // 1. Probe file size & range support
    let head = client.head(&url).send().await.map_err(|e| e.to_string())?;
    let total_bytes = head
        .headers()
        .get(CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);

    let supports_ranges = head
        .headers()
        .get(ACCEPT_RANGES)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.eq_ignore_ascii_case("bytes"))
        .unwrap_or(false);

    store
        .upsert_download(&DownloadRecord {
            id: download_id.clone(),
            url: url.clone(),
            save_path: save_path.clone(),
            total_bytes,
            status: "downloading".into(),
            speed_limit_bps: 0,
        })
        .map_err(|e| e.to_string())?;

    let writer = SparseWriter::open_or_create(&save_path, (total_bytes > 0).then_some(total_bytes))
        .map_err(|e| e.to_string())?;

    // Single-stream fallback if server doesn't support byte ranges
    let workers = if supports_ranges && total_bytes > 2 * 1024 * 1024 {
        max_workers.clamp(1, 32)
    } else {
        1
    };

    let saved_chunks = store.load_chunks(&download_id).unwrap_or_default();
    let stealer = Arc::new(if !saved_chunks.is_empty() {
        TailStealer::from_saved(saved_chunks)
    } else if total_bytes > 0 {
        TailStealer::from_initial_split(total_bytes, workers)
    } else {
        TailStealer::from_initial_split(u64::MAX / 2, 1)
    });

    // 2. Periodic SQLite WAL checkpoint + UI progress reporter (every 350ms)
    let on_progress = Arc::new(on_progress);
    let reporter_stealer = stealer.clone();
    let reporter_store = store.clone();
    let reporter_id = download_id.clone();
    let reporter_cancel = cancel_flag.clone();
    let reporter_cb = on_progress.clone();
    let reporter_done = Arc::new(AtomicBool::new(false));
    let reporter_done_flag = reporter_done.clone();

    let reporter_handle = tokio::spawn(async move {
        let mut last_bytes = 0u64;
        let mut last_tick = Instant::now();
        while !reporter_done_flag.load(Ordering::Relaxed)
            && !reporter_cancel.load(Ordering::Relaxed)
        {
            tokio::time::sleep(Duration::from_millis(350)).await;
            let (downloaded, snap) = reporter_stealer.snapshot();
            let _ = reporter_store.save_chunks_atomic(&reporter_id, &snap);

            let elapsed = last_tick.elapsed().as_secs_f64().max(0.001);
            let speed_bps = ((downloaded.saturating_sub(last_bytes)) as f64 / elapsed) as u64;
            last_bytes = downloaded;
            last_tick = Instant::now();

            reporter_cb(DownloadProgress {
                download_id: reporter_id.clone(),
                downloaded_bytes: downloaded,
                total_bytes,
                speed_bps,
                active_workers: workers,
            });
        }
    });

    // 3. Spawn parallel range workers with dynamic tail-stealing
    let mut handles = Vec::new();
    for _ in 0..workers {
        let client = client.clone();
        let url = url.clone();
        let writer = writer.clone();
        let stealer = stealer.clone();
        let g_throttle = global_throttle.clone();
        let t_throttle = task_throttle.clone();
        let cancel = cancel_flag.clone();

        handles.push(tokio::spawn(async move {
            while !cancel.load(Ordering::Relaxed) {
                let Some(mut chunk) = stealer.claim_or_steal() else {
                    break;
                };

                let mut req = client.get(&url);
                if supports_ranges && total_bytes > 0 {
                    req = req.header(RANGE, format!("bytes={}-{}", chunk.current_byte, chunk.end_byte));
                }

                let resp = match req.send().await {
                    Ok(r) => r,
                    Err(e) => {
                        stealer.release(chunk.chunk_id);
                        return Err(e.to_string());
                    }
                };

                let mut stream = resp.bytes_stream();
                while let Some(item) = stream.next().await {
                    if cancel.load(Ordering::Relaxed) {
                        stealer.release(chunk.chunk_id);
                        return Ok(());
                    }
                    let buf = item.map_err(|e| e.to_string())?;
                    if buf.is_empty() {
                        continue;
                    }

                    // Respect dynamic tail-stealing if another thread shrunk our end_byte!
                    let allowed_len = if total_bytes > 0 {
                        let max_rem = (chunk.end_byte.saturating_sub(chunk.current_byte)) + 1;
                        (buf.len() as u64).min(max_rem) as usize
                    } else {
                        buf.len()
                    };

                    if allowed_len == 0 {
                        break;
                    }

                    g_throttle.acquire(allowed_len).await;
                    t_throttle.acquire(allowed_len).await;

                    writer
                        .write_at(chunk.current_byte, &buf[..allowed_len])
                        .map_err(|e| e.to_string())?;

                    chunk.current_byte += allowed_len as u64;
                    if let Some(latest_end) =
                        stealer.advance_and_get_end(chunk.chunk_id, allowed_len as u64)
                    {
                        chunk.end_byte = latest_end;
                    }

                    if total_bytes > 0 && chunk.current_byte > chunk.end_byte {
                        break;
                    }
                }
                stealer.release(chunk.chunk_id);
            }
            Ok::<(), String>(())
        }));
    }

    for h in handles {
        h.await.map_err(|e| e.to_string())??;
    }

    reporter_done.store(true, Ordering::Relaxed);
    let _ = reporter_handle.await;

    let (downloaded, snap) = stealer.snapshot();
    let _ = store.save_chunks_atomic(&download_id, &snap);
    let _ = writer.sync();

    let final_status = if cancel_flag.load(Ordering::Relaxed) {
        "paused"
    } else {
        "completed"
    };

    store
        .upsert_download(&DownloadRecord {
            id: download_id,
            url,
            save_path,
            total_bytes: total_bytes.max(downloaded),
            status: final_status.into(),
            speed_limit_bps: 0,
        })
        .map_err(|e| e.to_string())?;

    Ok(())
}