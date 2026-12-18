use crate::{SaveError, SaveFs};
use std::collections::BTreeMap;

#[derive(Debug, Default, Clone)]
pub struct MemFs {
    pub files: BTreeMap<String, Vec<u8>>,
    writes: usize,
    fail: Option<usize>,
    crash: Option<usize>,
}
fn io() -> SaveError {
    std::io::Error::other("injected write failure").into()
}
impl MemFs {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn from_files(files: BTreeMap<String, Vec<u8>>) -> Self {
        Self {
            files,
            ..Self::default()
        }
    }
    pub fn reopen(self) -> Self {
        Self::from_files(self.files)
    }
    pub fn writes(&self) -> usize {
        self.writes
    }
    pub fn fail_on_write(&mut self, n: usize) {
        self.fail = Some(self.writes.saturating_add(n))
    }
    pub fn crash_after_writes(&mut self, n: usize) {
        self.crash = Some(self.writes.saturating_add(n))
    }
    fn live(&self) -> Result<(), SaveError> {
        if self.crash == Some(self.writes) {
            return Err(io());
        }
        Ok(())
    }
    fn before(&mut self) -> Result<(), SaveError> {
        self.live()?;
        if self.fail == Some(self.writes + 1) {
            self.fail = None;
            return Err(io());
        }
        self.writes += 1;
        Ok(())
    }
}
impl SaveFs for MemFs {
    fn list(&self) -> Result<Vec<String>, SaveError> {
        self.live()?;
        Ok(self.files.keys().cloned().collect())
    }
    fn read(&self, name: &str) -> Result<Vec<u8>, SaveError> {
        self.live()?;
        self.files
            .get(name)
            .cloned()
            .ok_or_else(|| std::io::ErrorKind::NotFound.into())
            .map_err(SaveError::Io)
    }
    fn write_atomic(&mut self, name: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.before()?;
        self.files.insert(name.into(), bytes.to_vec());
        Ok(())
    }
    fn rename(&mut self, from: &str, to: &str) -> Result<(), SaveError> {
        self.before()?;
        if self.files.contains_key(to) {
            return Err(std::io::Error::from(std::io::ErrorKind::AlreadyExists).into());
        }
        let b = self
            .files
            .remove(from)
            .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))?;
        self.files.insert(to.into(), b);
        Ok(())
    }
    fn remove(&mut self, name: &str) -> Result<(), SaveError> {
        self.before()?;
        self.files.remove(name);
        Ok(())
    }
}
