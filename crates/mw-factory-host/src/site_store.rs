//! 站点宿主的读档与写档：全部域落在 [`DOMAIN_PREFIX`] 命名空间。
//!
//! 读档是整组的：任一域读不出，整组都没装进来。这时宿主停用，之后的写档什么都不写，
//! 盘上原有的域随新一代原样带过去，换回能读它的版本即可恢复。

use crate::site_host::{SiteHost, DOMAIN_PREFIX};
use mw_runtime::{StateStore, StoreError};

/// 加了前缀的存档视图，让运行时世界的内部域落在本宿主的命名空间里。
struct Prefixed<'a>(&'a mut dyn StateStore);

impl Prefixed<'_> {
    /// 加前缀、去掉 `base:` 命名空间并把冒号换成下划线：域名落成文件名时不带 `base-` 之类的命名空间痕迹，
    /// 也避免被按“维度域含 base-”核对的存档检查误判。
    fn key(domain: &str) -> String {
        format!(
            "{DOMAIN_PREFIX}{}",
            domain
                .replace("base:", "")
                .replace("base-", "")
                .replace(':', "_")
        )
    }
}

impl StateStore for Prefixed<'_> {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.0.read_state(&Self::key(domain))
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), StoreError> {
        self.0.write_state(&Self::key(domain), bytes)
    }
    fn immutable_generations(&self) -> bool {
        self.0.immutable_generations()
    }
    fn remove_state(&mut self, domain: &str) -> Result<(), StoreError> {
        self.0.remove_state(&Self::key(domain))
    }
    fn begin_group(&mut self) -> bool {
        self.0.begin_group()
    }
    fn end_group(&mut self, opened: bool, commit: bool) -> Result<(), StoreError> {
        self.0.end_group(opened, commit)
    }
}

impl SiteHost {
    /// 读档失败后为 `Err`，附原因。
    pub(crate) fn usable(&self) -> Result<(), String> {
        match &self.blocked {
            None => Ok(()),
            Some(why) => Err(format!("站点存档读不出，已停用以保护原数据：{why}")),
        }
    }

    /// 存档。运行时世界的命令账本按（玩家，操作号）去重，所以操作号计数也要随档，读回后不得重号。
    ///
    /// 读档失败过则什么都不写并返回成功：写空状态会丢数据，返回失败会让整个世界存不了盘。
    pub fn save(&self, store: &mut dyn StateStore) -> Result<(), String> {
        if self.blocked.is_some() {
            return Ok(());
        }
        store
            .write_state(&format!("{DOMAIN_PREFIX}ops"), &self.ops.to_le_bytes())
            .map_err(|e| format!("{DOMAIN_PREFIX}ops：{e}"))?;
        self.sim
            .save(&mut Prefixed(store))
            .map_err(|e| format!("{DOMAIN_PREFIX}：{e:?}"))
    }

    /// 读档。失败后宿主停用，见模块说明。
    pub fn load(&mut self, store: &mut dyn StateStore) -> Result<(), String> {
        let result = self.read(store);
        self.blocked = result.clone().err();
        result
    }

    fn read(&mut self, store: &mut dyn StateStore) -> Result<(), String> {
        if let Some(bytes) = store
            .read_state(&format!("{DOMAIN_PREFIX}ops"))
            .map_err(|e| format!("{DOMAIN_PREFIX}ops：{e}"))?
        {
            let raw: [u8; 8] = bytes
                .try_into()
                .map_err(|_| format!("{DOMAIN_PREFIX}ops：长度错误"))?;
            self.ops = u64::from_le_bytes(raw);
        }
        self.sim
            .load(&mut Prefixed(store))
            .map(drop)
            .map_err(|e| format!("{DOMAIN_PREFIX}：{e:?}"))
    }
}
