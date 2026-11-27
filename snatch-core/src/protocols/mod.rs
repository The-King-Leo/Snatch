/// Phase 3 ready: SFTP, WebDAV, Cloud, Debrid, and Site Extractors implement this trait.
pub trait ProtocolAdapter: Send + Sync {
    fn scheme(&self) -> &'static str;
    fn can_handle(&self, url: &str) -> bool;
}