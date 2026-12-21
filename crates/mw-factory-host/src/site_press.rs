//! 站点页按钮经工厂命令按下：联机客户端只回传按钮键，由宿主装配时给的查找函数核对。
//!
//! 走 `Configure` 命令，设置文本是 [`SITE_SPEC`] 加按钮键，和其他机器设置一样记日志、可重放。

use crate::SiteHost;
use mw_world::BlockPos;

/// 站点按钮设置文本的前缀。
pub const SITE_SPEC: &str = "site:";

/// 按钮对应的站点命令：模块目标名、操作名、坐标之后的参数。
pub struct SiteCommand {
    /// 站点模块目标名。
    pub target: String,
    /// 操作名。
    pub op: String,
    /// 参数。
    pub args: String,
}

/// 查找 `pos` 处站点当前页面上键为 `key` 的按钮。
pub type SiteResolver = fn(&mw_runtime::World, [i32; 3], &str) -> Option<SiteCommand>;

impl SiteHost {
    /// 装上按钮查找函数；不装时任何站点按钮都按不了。
    pub fn set_resolver(&mut self, resolver: SiteResolver) {
        self.resolver = Some(resolver);
    }

    fn resolve(&self, pos: BlockPos, key: &str) -> Option<SiteCommand> {
        self.resolver?(self.sim(), [pos.x, pos.y, pos.z], key)
    }

    /// 那里有没有这个按钮。
    pub fn pressable(&self, pos: BlockPos, key: &str) -> bool {
        self.resolve(pos, key).is_some()
    }

    /// 按下按钮。站点拒绝命令时什么也不变：拒绝由站点状态决定，重放时结果相同。
    pub fn press(&mut self, pos: BlockPos, key: &str) -> Result<(), String> {
        let c = self
            .resolve(pos, key)
            .ok_or_else(|| format!("{pos:?} 处没有站点按钮 {key}"))?;
        if let Err(e) = self.command(&c.target, &c.op, pos, &c.args) {
            eprintln!("{e}");
        }
        Ok(())
    }
}

impl crate::FactoryState {
    /// 装配站点宿主。读档前调用，这样 [`crate::FactoryState::align`] 才能把站点读回来。
    pub fn install_sites(
        &mut self,
        modules: &mw_runtime::ModuleSet,
        bindings: &[crate::SiteBinding],
        registry: &mw_world::Registry,
    ) -> Result<(), String> {
        self.sites = Some(SiteHost::new(modules, bindings, registry)?);
        Ok(())
    }
}
