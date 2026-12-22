//! 落在单个文件里的账号实现。

use crate::file::{self, Record};
use crate::secret::{hash, matches, random, token_digest};
use crate::throttle::Throttle;
use crate::{Accounts, AuthError, Kind, Request, Session, FIRST_PLAYER};
use std::collections::{BTreeMap, HashMap};
use std::io;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};
use std::time::Duration;

/// 一个账号最多同时保留的登录凭证（大致是几台设备），超出时最旧的作废。
const TOKENS_PER_ACCOUNT: usize = 8;

/// 服主可调的注册与哈希策略。
#[derive(Clone, Debug)]
pub struct Policy {
    /// 非空时注册必须带上同样的邀请码。
    pub invite: Option<String>,
    /// 账号数量上限。
    pub max_accounts: usize,
    /// PBKDF2-HMAC-SHA256 迭代次数。只有测试应当调低。
    pub iterations: NonZeroU32,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            invite: None,
            max_accounts: 1000,
            iterations: NonZeroU32::new(600_000).expect("non zero"),
        }
    }
}

#[derive(Default)]
struct Table {
    /// 按小写账号名。
    accounts: BTreeMap<String, Record>,
    players: BTreeMap<u64, String>,
    tokens: HashMap<[u8; 32], u64>,
}

impl Table {
    fn insert(&mut self, record: Record) {
        let key = record.name.to_lowercase();
        self.players.insert(record.player, key.clone());
        for token in &record.tokens {
            self.tokens.insert(*token, record.player);
        }
        self.accounts.insert(key, record);
    }
}

/// 文件账号库。同一个文件同一时间只能由一个进程打开写入。
pub struct FileAccounts {
    path: PathBuf,
    policy: Policy,
    table: RwLock<Table>,
    throttle: Mutex<Throttle>,
}

fn valid_name(name: &str) -> bool {
    (2..=16).contains(&name.chars().count())
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
}

fn valid_password(password: &str) -> bool {
    (6..=128).contains(&password.len())
}

impl FileAccounts {
    /// 打开账号文件；文件不存在时从空表开始，第一次注册时创建。
    pub fn open(path: impl Into<PathBuf>, policy: Policy) -> io::Result<Self> {
        let path = path.into();
        let mut table = Table::default();
        for record in file::load(&path)? {
            table.insert(record);
        }
        Ok(Self {
            path,
            policy,
            table: RwLock::new(table),
            throttle: Mutex::default(),
        })
    }

    /// 账号文件路径。
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// 服主重设密码，同时作废该账号全部登录凭证。须在停服后调用。
    pub fn reset_password(&self, name: &str, password: &str) -> Result<(), AuthError> {
        if !valid_password(password) {
            return Err(AuthError::BadPassword);
        }
        let salt = random().ok_or(AuthError::Storage)?;
        let mut table = self.table.write().unwrap_or_else(|e| e.into_inner());
        let key = name.to_lowercase();
        let mut record = table
            .accounts
            .get(&key)
            .cloned()
            .ok_or(AuthError::Credentials)?;
        record.iterations = self.policy.iterations;
        record.salt = salt;
        record.hash = hash(record.iterations, &salt, password);
        let old = std::mem::take(&mut record.tokens);
        self.commit(&mut table, record, &old)
    }

    /// 先写盘再改内存：写不下时内存里也不生效。
    fn commit(
        &self,
        table: &mut Table,
        record: Record,
        revoked: &[[u8; 32]],
    ) -> Result<(), AuthError> {
        let key = record.name.to_lowercase();
        let rest = table.accounts.iter().filter(|(k, _)| **k != key);
        let all = rest.map(|(_, r)| r).chain(std::iter::once(&record));
        file::save(&self.path, all).map_err(|_| AuthError::Storage)?;
        for token in revoked {
            table.tokens.remove(token);
        }
        table.insert(record);
        Ok(())
    }

    fn register(&self, request: &Request<'_>) -> Result<Session, AuthError> {
        if let Some(invite) = &self.policy.invite {
            if invite != request.invite {
                return Err(AuthError::Invite);
            }
        }
        if !valid_name(request.name) {
            return Err(AuthError::BadName);
        }
        if !valid_password(request.password) {
            return Err(AuthError::BadPassword);
        }
        let salt = random().ok_or(AuthError::Storage)?;
        let token: [u8; 32] = random().ok_or(AuthError::Storage)?;
        let iterations = self.policy.iterations;
        let record = Record {
            player: 0,
            name: request.name.to_owned(),
            iterations,
            salt,
            hash: hash(iterations, &salt, request.password),
            tokens: vec![token_digest(&token)],
        };
        let mut table = self.table.write().unwrap_or_else(|e| e.into_inner());
        if table.accounts.contains_key(&request.name.to_lowercase()) {
            return Err(AuthError::NameTaken);
        }
        if table.accounts.len() >= self.policy.max_accounts {
            return Err(AuthError::Full);
        }
        let next = table
            .players
            .keys()
            .next_back()
            .map_or(FIRST_PLAYER, |p| p + 1);
        self.commit(
            &mut table,
            Record {
                player: next,
                ..record
            },
            &[],
        )?;
        Ok(Session {
            player: next,
            name: request.name.to_owned(),
            token,
        })
    }

    fn login(&self, request: &Request<'_>) -> Result<Session, AuthError> {
        let key = request.name.to_lowercase();
        let found = {
            let table = self.table.read().unwrap_or_else(|e| e.into_inner());
            table.accounts.get(&key).cloned()
        };
        let Some(found) = found.filter(|_| valid_password(request.password)) else {
            // 账号不存在时也做一次慢哈希，不让耗时暴露账号是否存在。
            hash(self.policy.iterations, &[0; 16], request.password);
            return Err(AuthError::Credentials);
        };
        if !matches(found.iterations, &found.salt, request.password, &found.hash) {
            return Err(AuthError::Credentials);
        }
        let token: [u8; 32] = random().ok_or(AuthError::Storage)?;
        let mut table = self.table.write().unwrap_or_else(|e| e.into_inner());
        // 哈希期间密码可能已被重设，重设后旧密码不能再换到凭证。
        let mut record = table
            .accounts
            .get(&key)
            .filter(|r| r.hash == found.hash)
            .cloned()
            .ok_or(AuthError::Credentials)?;
        record.tokens.push(token_digest(&token));
        let excess = record.tokens.len().saturating_sub(TOKENS_PER_ACCOUNT);
        let revoked: Vec<_> = record.tokens.drain(..excess).collect();
        let session = Session {
            player: record.player,
            name: record.name.clone(),
            token,
        };
        self.commit(&mut table, record, &revoked)?;
        Ok(session)
    }
}

impl Accounts for FileAccounts {
    fn authenticate(&self, request: &Request<'_>, now: Duration) -> Result<Session, AuthError> {
        let key = request.name.to_lowercase();
        let lock = || self.throttle.lock().unwrap_or_else(|e| e.into_inner());
        if key.len() > 64 {
            return Err(AuthError::BadName);
        }
        if !lock().admit(&key, now) {
            return Err(AuthError::Locked);
        }
        let result = match request.kind {
            Kind::Register => self.register(request),
            Kind::Login => self.login(request),
        };
        match result {
            Ok(_) => lock().succeed(&key),
            // 邀请码猜错和密码猜错一样计数。
            Err(AuthError::Credentials | AuthError::Invite) => lock().fail(&key, now),
            Err(_) => {}
        }
        result
    }

    fn resolve(&self, token_sha256: &[u8; 32]) -> Option<u64> {
        let table = self.table.read().unwrap_or_else(|e| e.into_inner());
        table.tokens.get(token_sha256).copied()
    }

    fn is_member(&self, player: u64) -> bool {
        let table = self.table.read().unwrap_or_else(|e| e.into_inner());
        table.players.contains_key(&player)
    }

    fn members(&self) -> Vec<u64> {
        let table = self.table.read().unwrap_or_else(|e| e.into_inner());
        table.players.keys().copied().collect()
    }

    fn name_of(&self, player: u64) -> Option<String> {
        let table = self.table.read().unwrap_or_else(|e| e.into_inner());
        let key = table.players.get(&player)?;
        table.accounts.get(key).map(|r| r.name.clone())
    }
}

#[cfg(test)]
mod tests;
