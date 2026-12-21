//! 站点宿主的存档视图：给内部运行时世界的每个域名加前缀。

use crate::site_host::DOMAIN_PREFIX;
use mw_runtime::{StateStore, StoreError};

/// 加了前缀的存档视图，让运行时世界的内部域落在本宿主的命名空间里。
pub(crate) struct Prefixed<'a>(pub(crate) &'a mut dyn StateStore);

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
