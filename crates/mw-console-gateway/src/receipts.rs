//! Command receipts that outlive the process, so a command resent after a
//! restart is answered from the record instead of running again.
//!
//! One [`Ledger`] per paired device, because operation numbers are only
//! ordered within a device. With a directory the whole set is rewritten to
//! `commands.bin` after every commit.
use mw_console::{Ledger, LedgerCheck};
use std::collections::BTreeMap;
use std::path::PathBuf;

const FILE: &str = "commands.bin";

#[derive(Default)]
pub(crate) struct Receipts {
    devices: BTreeMap<(u64, u32), Ledger>,
    dir: Option<PathBuf>,
}

impl Receipts {
    pub(crate) fn open(dir: Option<PathBuf>) -> Result<Self, String> {
        let mut devices = BTreeMap::new();
        if let Some(Ok(bytes)) = dir.as_ref().map(|d| std::fs::read(d.join(FILE))) {
            devices = decode(&bytes).ok_or_else(|| format!("{FILE}: damaged"))?;
        }
        Ok(Self { devices, dir })
    }

    pub(crate) fn check(&self, who: (u64, u32), op: u64, hash: u64) -> LedgerCheck {
        self.devices
            .get(&who)
            .map_or(LedgerCheck::New, |l| l.check(who.0, op, hash))
    }

    /// Records a receipt and saves. A failed write keeps the receipt in memory
    /// and returns `false`; the next commit writes it again.
    pub(crate) fn commit(
        &mut self,
        who: (u64, u32),
        op: u64,
        hash: u64,
        body: Vec<u8>,
        now_ms: u64,
    ) -> bool {
        let ledger = self.devices.entry(who).or_default();
        ledger.prune(now_ms);
        ledger.commit(who.0, op, hash, body, now_ms);
        let Some(dir) = &self.dir else { return true };
        let tmp = dir.join(format!("{FILE}.tmp"));
        std::fs::write(&tmp, encode(&self.devices))
            .and_then(|_| std::fs::rename(&tmp, dir.join(FILE)))
            .is_ok()
    }
}

/// Entries of `account u64, device u32, length u32, ledger bytes`.
fn encode(devices: &BTreeMap<(u64, u32), Ledger>) -> Vec<u8> {
    let mut out = Vec::new();
    for ((account, device), ledger) in devices {
        let bytes = ledger.encode();
        out.extend_from_slice(&account.to_le_bytes());
        out.extend_from_slice(&device.to_le_bytes());
        out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&bytes);
    }
    out
}

fn decode(mut bytes: &[u8]) -> Option<BTreeMap<(u64, u32), Ledger>> {
    let mut out = BTreeMap::new();
    while !bytes.is_empty() {
        let (head, rest) = bytes.split_at_checked(16)?;
        let account = u64::from_le_bytes(head[..8].try_into().ok()?);
        let device = u32::from_le_bytes(head[8..12].try_into().ok()?);
        let len = u32::from_le_bytes(head[12..].try_into().ok()?);
        let (ledger, rest) = rest.split_at_checked(len as usize)?;
        out.insert((account, device), Ledger::decode(ledger).ok()?);
        bytes = rest;
    }
    Some(out)
}
