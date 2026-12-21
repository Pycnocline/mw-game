use serde_json::Value;
use std::path::PathBuf;

/// Read-only data the gateway may publish. The host implements this on top of
/// its own simulation; the gateway never sees world internals.
pub trait ViewSource: Send + Sync {
    /// Monotonic view version. Equal versions mean identical content.
    fn version(&self) -> u64;
    /// Overview visible to `account`, or `None` if the account sees nothing.
    /// The JSON shape is the one in `web/mock/views.json`.
    fn overview(&self, account: u64) -> Option<Value>;
}

/// Serves one JSON file (re-read on every call) to every account. It is meant
/// for demos and for developing the page against sample data.
pub struct FileSource {
    path: PathBuf,
}

impl FileSource {
    /// Creates a source reading `path`.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }
    fn load(&self) -> Option<Value> {
        serde_json::from_slice(&std::fs::read(&self.path).ok()?).ok()
    }
}

impl ViewSource for FileSource {
    fn version(&self) -> u64 {
        self.load()
            .and_then(|v| v.get("version")?.as_u64())
            .unwrap_or(0)
    }
    fn overview(&self, _account: u64) -> Option<Value> {
        self.load()
    }
}
