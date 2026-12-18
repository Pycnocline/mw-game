use crate::{codec, AuthError, TokenHash};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const IDLE_MS: u64 = 2_592_000_000;
pub const MAX_AGE_MS: u64 = 15_552_000_000;
pub const MAX_DEVICES: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeviceInfo {
    pub id: u32,
    pub name: String,
    pub created_ms: u64,
    pub last_used_ms: u64,
    pub revoked: bool,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Device {
    expired: Option<Expiry>,
    account: u64,
    info: DeviceInfo,
}
#[derive(Clone, Copy, Serialize, Deserialize)]
enum Expiry {
    Idle,
    Age,
}
#[derive(Default)]
pub struct Devices {
    by_hash: BTreeMap<TokenHash, Device>,
    by_id: BTreeMap<(u64, u32), TokenHash>,
}
impl Devices {
    pub fn new() -> Self {
        Self::default()
    }
    /// Ids are scoped to this account. Bind subsequent requests to both identifiers.
    pub fn add(
        &mut self,
        account: u64,
        name: &str,
        token: &[u8; 32],
        now_ms: u64,
    ) -> Result<u32, AuthError> {
        if name.len() > 32 {
            return Err(AuthError::NameTooLong);
        }
        let hash = TokenHash::of(token);
        if self.by_hash.contains_key(&hash) {
            return Err(AuthError::DuplicateToken);
        }
        let mut last = 0;
        let mut active = 0;
        for ((_, id), key) in self.by_id.range((account, 0)..=(account, u32::MAX)) {
            last = *id;
            if !self.by_hash[key].info.revoked {
                active += 1;
            }
        }
        if active >= MAX_DEVICES {
            return Err(AuthError::TooManyDevices);
        }
        let id = last.checked_add(1).ok_or(AuthError::Exhausted)?;
        let info = DeviceInfo {
            id,
            name: name.to_owned(),
            created_ms: now_ms,
            last_used_ms: now_ms,
            revoked: false,
        };
        self.by_id.insert((account, id), hash);
        self.by_hash.insert(
            hash,
            Device {
                account,
                info,
                expired: None,
            },
        );
        Ok(id)
    }
    pub fn authenticate(&mut self, token: &[u8; 32], now_ms: u64) -> Result<(u64, u32), AuthError> {
        let device = self
            .by_hash
            .get_mut(&TokenHash::of(token))
            .ok_or(AuthError::Unknown)?;
        let info = &mut device.info;
        if info.revoked {
            return Err(AuthError::Revoked);
        }
        match device.expired {
            Some(Expiry::Age) => return Err(AuthError::ExpiredAge),
            Some(Expiry::Idle) => return Err(AuthError::ExpiredIdle),
            None => {}
        }
        let since = now_ms
            .checked_sub(info.last_used_ms)
            .ok_or(AuthError::TimeWentBack)?;
        if now_ms - info.created_ms > MAX_AGE_MS {
            device.expired = Some(Expiry::Age);
            return Err(AuthError::ExpiredAge);
        }
        if since > IDLE_MS {
            device.expired = Some(Expiry::Idle);
            return Err(AuthError::ExpiredIdle);
        }
        info.last_used_ms = now_ms;
        Ok((device.account, info.id))
    }
    pub fn revoke(&mut self, account: u64, device: u32) -> Result<(), AuthError> {
        let key = self
            .by_id
            .get(&(account, device))
            .ok_or(AuthError::Unknown)?;
        let record = self.by_hash.get_mut(key).ok_or(AuthError::Corrupt)?;
        record.info.revoked = true;
        Ok(())
    }
    pub fn revoke_all(&mut self, account: u64) -> u32 {
        let mut n = 0;
        for d in self
            .by_hash
            .values_mut()
            .filter(|d| d.account == account && !d.info.revoked)
        {
            d.info.revoked = true;
            n += 1;
        }
        n
    }
    pub fn list(&self, account: u64) -> Vec<DeviceInfo> {
        self.by_id
            .range((account, 0)..=(account, u32::MAX))
            .map(|(_, key)| self.by_hash[key].info.clone())
            .collect()
    }
    pub fn encode(&self) -> Vec<u8> {
        codec::encode(b'D', &self.by_hash.iter().collect::<Vec<_>>())
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, AuthError> {
        let records: Vec<(TokenHash, Device)> = codec::decode(b'D', bytes)?;
        let mut out = Self::new();
        let mut active = BTreeMap::<u64, BTreeSet<u32>>::new();
        for (key, device) in records {
            let d = &device.info;
            if d.name.len() > 32
                || d.id == 0
                || d.created_ms > d.last_used_ms
                || d.last_used_ms - d.created_ms > MAX_AGE_MS
            {
                return Err(AuthError::Corrupt);
            }
            if !d.revoked {
                let ids = active.entry(device.account).or_default();
                ids.insert(d.id);
                if ids.len() > MAX_DEVICES {
                    return Err(AuthError::Corrupt);
                }
            }
            if out.by_id.insert((device.account, d.id), key).is_some()
                || out.by_hash.insert(key, device).is_some()
            {
                return Err(AuthError::Corrupt);
            }
        }
        Ok(out)
    }
}
