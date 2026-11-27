# Snatch Future Platform Targets (Zero Engine Rewrite)
All download, torrent, checksum, and state logic lives in `../snatch-core`.

- **Windows & Linux:** Tauri v2 desktop wrapper calling `snatch-core` directly as a Rust dependency.
- **iOS:** SwiftUI app consuming `snatch-core` via `uniffi-bindgen --language swift`.
- **CLI (`snatch-cli`):** Thin Rust CLI binary sharing `snatch-core`.