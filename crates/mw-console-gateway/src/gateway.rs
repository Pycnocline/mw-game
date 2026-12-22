use crate::command::Commands;
use mw_console::Limiter;
use mw_console_auth::{AuthError, Devices, PairCodes};
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::PathBuf;
use std::sync::Mutex;

/// Why a gateway call failed. Messages are safe to show to the browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GatewayError {
    /// Pairing code or token not accepted.
    Auth(AuthError),
    /// Too many requests; retry after the given milliseconds.
    RateLimited(u64),
    /// Saving state failed, so nothing was handed out.
    Storage,
    /// The operating system gave no random bytes.
    Random,
}

/// Result of a successful pairing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paired {
    /// Account the device belongs to.
    pub account: u64,
    /// Device id inside the account.
    pub device: u32,
    /// Hex token. Shown once; only its hash is stored.
    pub token: String,
}

struct State {
    codes: PairCodes,
    devices: Devices,
    pair_limit: Limiter,
    read_limits: BTreeMap<(u64, u32), Limiter>,
}

/// Pairing, device tokens and request limits. Pure of networking.
pub struct Gateway {
    state: Mutex<State>,
    dir: Option<PathBuf>,
    pub(crate) commands: Commands,
}

// A map view loads a few dozen tiles at once, so reads are generous.
const READ_PER_MINUTE: u32 = 900;
const READ_BURST: u32 = 150;

fn random_u64() -> Result<u64, GatewayError> {
    let mut b = [0u8; 8];
    getrandom::fill(&mut b).map_err(|_| GatewayError::Random)?;
    Ok(u64::from_le_bytes(b))
}

impl Gateway {
    /// Records that a device opened a camera: one line per opening in
    /// `camera-audit.log` under the state directory.
    pub(crate) fn audit_camera(&self, account: u64, device: u32, id: &str, now_ms: u64) {
        use std::io::Write as _;
        let Some(dir) = &self.dir else { return };
        let line = format!("{now_ms} account={account} device={device} camera={id}\n");
        let written = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("camera-audit.log"))
            .and_then(|mut f| f.write_all(line.as_bytes()));
        if let Err(e) = written {
            eprintln!("监控审计写入失败：{e}");
        }
    }

    /// New gateway. With `dir`, devices, open codes and command receipts
    /// survive restarts.
    pub fn open(dir: Option<PathBuf>) -> Result<Self, String> {
        let (mut codes, mut devices) = (PairCodes::new(), Devices::new());
        if let Some(d) = &dir {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
            if let Ok(b) = std::fs::read(d.join("codes.bin")) {
                codes = PairCodes::decode(&b).map_err(|e| format!("codes.bin: {e:?}"))?;
            }
            if let Ok(b) = std::fs::read(d.join("devices.bin")) {
                devices = Devices::decode(&b).map_err(|e| format!("devices.bin: {e:?}"))?;
            }
        }
        let commands = Commands::open(dir.clone())?;
        Ok(Self {
            commands,
            state: Mutex::new(State {
                codes,
                devices,
                pair_limit: Limiter::new(10, 5),
                read_limits: BTreeMap::new(),
            }),
            dir,
        })
    }

    fn save(&self, s: &State) -> Result<(), GatewayError> {
        let Some(dir) = &self.dir else { return Ok(()) };
        for (name, bytes) in [
            ("codes.bin", s.codes.encode()),
            ("devices.bin", s.devices.encode()),
        ] {
            let tmp = dir.join(format!("{name}.tmp"));
            std::fs::write(&tmp, bytes)
                .and_then(|_| std::fs::rename(&tmp, dir.join(name)))
                .map_err(|_| GatewayError::Storage)?;
        }
        Ok(())
    }

    /// Issues a pairing code for `account`. The host shows it to the player.
    pub fn issue_code(&self, account: u64, now_ms: u64) -> Result<String, GatewayError> {
        let mut s = self.state.lock().unwrap();
        s.codes.prune(now_ms);
        let code = s
            .codes
            .issue(account, random_u64()?, now_ms)
            .map_err(GatewayError::Auth)?;
        self.save(&s)?;
        Ok(code)
    }

    /// Exchanges a code for a device token. The state is saved before the
    /// token is returned.
    pub fn pair(&self, code: &str, name: &str, now_ms: u64) -> Result<Paired, GatewayError> {
        let mut s = self.state.lock().unwrap();
        s.pair_limit
            .try_take(now_ms)
            .map_err(|r| GatewayError::RateLimited(r.retry_after_ms))?;
        let mut raw = [0u8; 32];
        getrandom::fill(&mut raw).map_err(|_| GatewayError::Random)?;
        let account = s.codes.redeem(code, now_ms).map_err(GatewayError::Auth)?;
        let device = s
            .devices
            .add(account, name, &raw, now_ms)
            .map_err(GatewayError::Auth)?;
        self.save(&s)?;
        let token = raw.iter().fold(String::with_capacity(64), |mut t, b| {
            let _ = write!(t, "{b:02x}");
            t
        });
        Ok(Paired {
            account,
            device,
            token,
        })
    }

    /// Marks an operation as already applied, so a browser that resends it
    /// gets `result` back and the host is not asked again. Hosts call this
    /// while recovering from their own journal; `hash` is
    /// [`fingerprint`](crate::fingerprint) of the original command. Returns
    /// `false` if the record could not be saved.
    pub fn restore_command(
        &self,
        (account, device): (u64, u32),
        op: u64,
        hash: u64,
        result: &serde_json::Value,
        now_ms: u64,
    ) -> bool {
        self.commands
            .restore((account, device), op, hash, result, now_ms)
    }

    /// Checks a hex token and charges the device's read limit.
    pub fn authenticate(&self, token: &str, now_ms: u64) -> Result<(u64, u32), GatewayError> {
        let raw = parse_token(token).ok_or(GatewayError::Auth(AuthError::Unknown))?;
        let mut s = self.state.lock().unwrap();
        let who = s
            .devices
            .authenticate(&raw, now_ms)
            .map_err(GatewayError::Auth)?;
        s.read_limits
            .entry(who)
            .or_insert_with(|| Limiter::new(READ_PER_MINUTE, READ_BURST))
            .try_take(now_ms)
            .map_err(|r| GatewayError::RateLimited(r.retry_after_ms))?;
        Ok(who)
    }

    /// Revokes one device, for the account's own "sign out" button.
    pub fn revoke(&self, account: u64, device: u32) -> Result<(), GatewayError> {
        let mut s = self.state.lock().unwrap();
        s.devices
            .revoke(account, device)
            .map_err(GatewayError::Auth)?;
        self.save(&s)
    }
}

fn parse_token(t: &str) -> Option<[u8; 32]> {
    if t.len() != 64 || !t.is_ascii() {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&t[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod tests;
