pub mod config;
pub mod db;
pub mod http_engine;
pub mod protocols;

use crate::config::{categorize_filename, EngineConfig, SpeedPreset};
use crate::db::StateStore;
use crate::http_engine::throttle::BandwidthThrottle;
use crate::http_engine::{build_http_client, run_http_download};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tokio::runtime::Runtime;
use uuid::Uuid;

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum SnatchError {
    #[error("Database error: {msg}")]
    Database { msg: String },
    #[error("Network error: {msg}")]
    Network { msg: String },
    #[error("Engine error: {msg}")]
    Engine { msg: String },
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct ProgressEvent {
    pub download_id: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub speed_bps: u64,
    pub active_workers: u32,
}

#[uniffi::export(callback_interface)]
pub trait SnatchEventListener: Send + Sync {
    fn on_progress(&self, event: ProgressEvent);
    fn on_state_changed(&self, download_id: String, status: String, error_msg: Option<String>);
}

#[derive(uniffi::Object)]
pub struct SnatchEngine {
    rt: Runtime,
    config: Mutex<EngineConfig>,
    store: Arc<StateStore>,
    global_throttle: BandwidthThrottle,
    active_cancels: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
}

#[uniffi::export]
impl SnatchEngine {
    #[uniffi::constructor]
    pub fn new(config: EngineConfig) -> Result<Arc<Self>, SnatchError> {
        let rt = Runtime::new().map_err(|e| SnatchError::Engine { msg: e.to_string() })?;
        let store = StateStore::open(&config.db_path)
            .map_err(|e| SnatchError::Database { msg: e.to_string() })?;
        let global_throttle = BandwidthThrottle::new(config.global_speed_limit_bps);

        Ok(Arc::new(Self {
            rt,
            config: Mutex::new(config),
            store: Arc::new(store),
            global_throttle,
            active_cancels: Arc::new(Mutex::new(HashMap::new())),
        }))
    }

    pub fn set_global_speed_preset(&self, preset: SpeedPreset) {
        self.global_throttle.set_limit(preset.bytes_per_sec());
    }

    pub fn set_global_speed_limit_bps(&self, bytes_per_sec: u64) {
        self.global_throttle.set_limit(bytes_per_sec);
    }

    pub fn suggest_category(&self, filename: String) -> String {
        categorize_filename(&filename).to_string()
    }

    pub fn refresh_expired_url(&self, download_id: String, new_url: String) -> Result<(), SnatchError> {
        self.store
            .update_download_url(&download_id, &new_url)
            .map_err(|e| SnatchError::Database { msg: e.to_string() })
    }

    pub fn start_download(
        &self,
        url: String,
        save_path: String,
        existing_id: Option<String>,
        per_task_limit_bps: u64,
        listener: Box<dyn SnatchEventListener>,
    ) -> Result<String, SnatchError> {
        let id = existing_id.unwrap_or_else(|| Uuid::new_v4().to_string());
        let cfg = self.config.lock().unwrap().clone();
        let client = build_http_client(&cfg.proxy)
            .map_err(|e| SnatchError::Network { msg: e.to_string() })?;

        let cancel_flag = Arc::new(AtomicBool::new(false));
        self.active_cancels
            .lock()
            .unwrap()
            .insert(id.clone(), cancel_flag.clone());

        let store = self.store.clone();
        let g_throttle = self.global_throttle.clone();
        let t_throttle = BandwidthThrottle::new(per_task_limit_bps);
        let id_clone = id.clone();
        let listener = Arc::new(listener);
        let listener_done = listener.clone();
        let cancels = self.active_cancels.clone();

        self.rt.spawn(async move {
            let res = run_http_download(
                client,
                store,
                id_clone.clone(),
                url,
                save_path,
                cfg.max_connections_per_file,
                g_throttle,
                t_throttle,
                cancel_flag.clone(),
                move |p| {
                    listener.on_progress(ProgressEvent {
                        download_id: p.download_id,
                        downloaded_bytes: p.downloaded_bytes,
                        total_bytes: p.total_bytes,
                        speed_bps: p.speed_bps,
                        active_workers: p.active_workers,
                    });
                },
            )
            .await;

            cancels.lock().unwrap().remove(&id_clone);

            match res {
                Ok(()) => {
                    let status = if cancel_flag.load(Ordering::Relaxed) {
                        "paused"
                    } else {
                        "completed"
                    };
                    listener_done.on_state_changed(id_clone, status.into(), None);
                }
                Err(err) => {
                    listener_done.on_state_changed(id_clone, "failed".into(), Some(err));
                }
            }
        });

        Ok(id)
    }

    pub fn pause_download(&self, download_id: String) {
        if let Some(flag) = self.active_cancels.lock().unwrap().get(&download_id) {
            flag.store(true, Ordering::Relaxed);
        }
    }
}