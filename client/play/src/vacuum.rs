//! 吸物箱的名单来自箱内样品。单机操作本地工厂，联机只发送使用请求。

use crate::survival::Survival;
use crate::VoxelGame;
use mw_factory_host::{is_vacuum_card, VACUUM_BLOCK};
use mw_world::{BlockPos, BlockRegistry, World, WorldEvent};

/// 手动存档可能早于下一次事件分派。只同步名单与拍期，不提前执行吸取。
pub(crate) fn settle(simulation: &mut crate::host::Host, world: &World, events: &[WorldEvent]) {
    // 同一批方块事件也要清掉同频入口的登记（工厂线专属，纯底座构建没有这条）。
    crate::frequency::forget_entries(simulation, events);
    let now = simulation.now_ms();
    if let Some(factory) = simulation
        .edit(mw_mod_logistics::LOGISTICS_ID)
        .and_then(|p| p.factory.as_mut())
    {
        factory.vacuum.on_events(world, events, now);
    }
}

impl VoxelGame {
    /// 当前位置是已加载的吸物箱时返回真，联机只查可见方块。
    pub fn is_vacuum_chest(&self, pos: BlockPos) -> bool {
        self.registry
            .lookup(VACUUM_BLOCK)
            .is_some_and(|id| self.block(pos) == Some(id))
    }

    pub(crate) fn vacuum_card_at<'a>(
        &self,
        pos: BlockPos,
        survival: Option<&'a Survival<'_>>,
    ) -> Option<&'a str> {
        let s = survival?;
        let key = &s.items.get(s.inv.held()?.item).key;
        (is_vacuum_card(key) && self.is_vacuum_chest(pos)).then_some(key)
    }

    /// 查看单机吸物箱的名单。没有卡时不限制物品种类，空名单拒收全部。
    pub fn vacuum_filter(&self, pos: BlockPos) -> Option<&[String]> {
        self.dim
            .simulation
            .state()
            .factory
            .as_ref()?
            .vacuum
            .allow([pos.x, pos.y, pos.z])
    }

    /// 给已登记的单机吸物箱设置名单，物品使用本局物品表的稳定名称。
    pub fn set_vacuum_filter(
        &mut self,
        pos: BlockPos,
        filter: Option<Vec<String>>,
    ) -> Result<(), String> {
        if !self.is_vacuum_chest(pos) {
            return Err("这里没有吸物箱".into());
        }
        let state = self
            .dim
            .simulation
            .edit(mw_mod_logistics::LOGISTICS_ID)
            .ok_or("物流模块未启用")?;
        if filter
            .iter()
            .flatten()
            .any(|name| state.base.items.id(name).is_none())
        {
            return Err("吸物箱名单里有未登记的物品".into());
        }
        let site = &mut state.factory.as_mut().ok_or("工厂未启用")?.vacuum;
        if !site.set_allow([pos.x, pos.y, pos.z], filter) {
            return Err("吸物箱未登记或名单无效".into());
        }
        Ok(())
    }

    pub(crate) fn use_vacuum_card(
        &mut self,
        pos: BlockPos,
        survival: Option<&Survival<'_>>,
        notices: &mut Vec<String>,
    ) -> bool {
        let Some(card) = self.vacuum_card_at(pos, survival) else {
            return false;
        };
        if !crate::actions::vacuum::enabled(&self.dim.simulation) {
            return false;
        }
        let now = self.dim.simulation.now_ms();
        let Some(state) = self.dim.simulation.edit(mw_mod_logistics::LOGISTICS_ID) else {
            return false;
        };
        let Some(factory) = state.factory.as_mut() else {
            return false;
        };
        let at = [pos.x, pos.y, pos.z];
        let samples = if factory.vacuum.allow(at).is_some() {
            Vec::new()
        } else {
            let Some(chest) = state.base.chests.chest_at(self.dim.streamer.world(), pos) else {
                return false;
            };
            let chest = chest.read().unwrap_or_else(|e| e.into_inner());
            let names = chest
                .slots()
                .iter()
                .flatten()
                .map(|s| state.base.items.get(s.item).key.clone());
            mw_factory_host::vacuum_samples(card, names)
        };
        // 首次加载区块后，右键可早于本帧的方块事件。
        factory.vacuum.place(at, now);
        if !factory.vacuum.toggle_card(at, samples) {
            return false;
        }
        notices.push(match factory.vacuum.allow(at) {
            None => crate::i18n::tr("play.vacuum.cleared"),
            Some([]) => crate::i18n::tr("play.vacuum.empty"),
            Some(items) => crate::i18n::tr_args(
                "play.vacuum.enabled",
                &[("count", &items.len().to_string())],
            ),
        });
        true
    }
}
