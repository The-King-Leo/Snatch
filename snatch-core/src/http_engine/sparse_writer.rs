use std::fs::{File, OpenOptions};
use std::io;
use std::path::Path;
use std::sync::Arc;

#[cfg(unix)]
use std::os::unix::fs::FileExt;
#[cfg(windows)]
use std::os::windows::fs::FileExt;

/// Thread-safe, zero-merge positional writer.
/// Pre-allocates the target file and writes chunks directly to exact byte offsets.
#[derive(Clone)]
pub struct SparseWriter {
    file: Arc<File>,
}

impl SparseWriter {
    pub fn open_or_create(path: impl AsRef<Path>, total_size: Option<u64>) -> io::Result<Self> {
        if let Some(parent) = path.as_ref().parent() {
            std::fs::create_dir_all(parent)?;
        }

        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .open(path)?;

        if let Some(size) = total_size {
            if file.metadata()?.len() != size {
                file.set_len(size)?;
            }
        }

        Ok(Self {
            file: Arc::new(file),
        })
    }

    /// Direct positional write (thread-safe: does NOT move a shared file cursor!)
    pub fn write_at(&self, offset: u64, data: &[u8]) -> io::Result<()> {
        #[cfg(unix)]
        {
            self.file.write_all_at(data, offset)
        }
        #[cfg(windows)]
        {
            let mut written = 0;
            while written < data.len() {
                let n = self.file.seek_write(&data[written..], offset + written as u64)?;
                if n == 0 {
                    return Err(io::Error::new(io::ErrorKind::WriteZero, "failed seek_write"));
                }
                written += n;
            }
            Ok(())
        }
    }

    pub fn sync(&self) -> io::Result<()> {
        self.file.sync_data()
    }
}