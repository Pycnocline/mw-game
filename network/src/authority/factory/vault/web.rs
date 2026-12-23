//! 网页下单页要读的库网内容。

use super::super::FactoryHost;
use mw_world::BlockPos;
use std::collections::BTreeMap;

impl FactoryHost {
    /// 在线终端的坐标。
    pub(in crate::authority) fn vault_terminals(&self) -> Vec<[i32; 3]> {
        let found = self.vault.as_ref().map(|v| v.net.online_terminals());
        found
            .unwrap_or_default()
            .into_iter()
            .map(|p| [p.x, p.y, p.z])
            .collect()
    }

    /// 网页下单页里的一个终端。
    pub(in crate::authority) fn vault_web_view(
        &mut self,
        at: BlockPos,
        external: &BTreeMap<u32, u64>,
    ) -> Option<serde_json::Value> {
        let view = self.vault_view_with([at.x, at.y, at.z], None, external)?;
        Some(view.web_json(at, &self.vault.as_ref()?.items))
    }
}
