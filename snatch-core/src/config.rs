use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, uniffi::Enum)]
pub enum SpeedPreset {
    Low,       // 512 KB/s
    Medium,    // 2 MB/s
    High,      // 10 MB/s
    Unlimited, // 0 = no cap
}

impl SpeedPreset {
    pub fn bytes_per_sec(&self) -> u64 {
        match self {
            SpeedPreset::Low => 512 * 1024,
            SpeedPreset::Medium => 2 * 1024 * 1024,
            SpeedPreset::High => 10 * 1024 * 1024,
            SpeedPreset::Unlimited => 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct ProxyConfig {
    /// e.g. "http://127.0.0.1:8080", "https://...", or "socks5h://127.0.0.1:1080"
    pub url: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct EngineConfig {
    pub db_path: String,
    pub max_connections_per_file: u32, // 4 to 32
    pub global_speed_limit_bps: u64,   // 0 = unlimited
    pub proxy: ProxyConfig,
}

/// Auto-categorize files into Downloads/Snatch/<Category>/
pub fn categorize_filename(filename: &str) -> &'static str {
    let ext = filename.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "mp4" | "mkv" | "webm" | "mov" | "avi" => "Videos",
        "mp3" | "opus" | "m4a" | "flac" | "wav" | "ogg" => "Music",
        "pdf" | "docx" | "xlsx" | "pptx" | "txt" | "epub" => "Docs",
        "zip" | "rar" | "7z" | "tar" | "gz" => "Archives",
        "apk" | "apks" | "xapk" => "APKs",
        "torrent" => "Torrents",
        _ => "Other",
    }
}