//! 站点宿主的客户端入口：按位置给站点发命令、读视图。窗口与样板场景都经这里，不直接碰工厂状态。
#[cfg(feature = "husbandry")]
mod bees;
use crate::game::VoxelGame;
use mw_world::BlockPos;

impl VoxelGame {
    /// 把天气告诉工厂：集雨桶和光伏按所在地区算。
    #[cfg(feature = "factory")]
    pub(crate) fn report_rain(&mut self, raining: bool) {
        let columns = self.dim.precipitation.clone();
        let at = move |p: BlockPos| columns(p.x, p.z).at_height(p.y);
        if let Some(factory) = self
            .dim
            .simulation
            .edit(mw_mod_machine::MACHINE_ID)
            .and_then(|s| s.factory.as_mut())
        {
            factory.report_weather(raining, std::sync::Arc::new(at));
        }
    }

    /// 向 `target` 站点模块在 `pos` 处的站点发一条命令，`args` 为空白分隔的参数。站点宿主未装配时报错。
    pub fn site_command(
        &mut self,
        target: &str,
        op: &str,
        pos: BlockPos,
        args: &str,
    ) -> Result<Vec<u8>, String> {
        let sites = self
            .dim
            .simulation
            .edit(mw_mod_machine::MACHINE_ID)
            .and_then(|s| s.factory.as_mut())
            .and_then(|f| f.sites.as_mut())
            .ok_or("站点宿主未装配")?;
        sites.command(target, op, pos, args)
    }

    /// `pos` 处充谐台上的四种基谐；那里不是充谐台为 `None`。
    #[cfg(feature = "factory")]
    pub fn charger_stock(&mut self, pos: BlockPos) -> Option<[u32; 4]> {
        let f = self
            .dim
            .simulation
            .edit(mw_mod_machine::MACHINE_ID)?
            .factory
            .as_mut()?;
        mw_packs::charger_stock(f.sites.as_ref()?.sim(), [pos.x, pos.y, pos.z])
    }

    /// 向不绑方块的世界级系统（团队研究、谐质装备）发一条命令，`text` 原样为负载。站点宿主未装配时报错。
    pub fn site_system_command(
        &mut self,
        target: &str,
        player: u64,
        text: &str,
    ) -> Result<Vec<u8>, String> {
        let sites = self
            .dim
            .simulation
            .edit(mw_mod_machine::MACHINE_ID)
            .and_then(|s| s.factory.as_mut())
            .and_then(|f| f.sites.as_mut())
            .ok_or("站点宿主未装配")?;
        sites.system_command(target, player, text)
    }

    /// 发一条玩家意图（研究登记、解锁）。`held` 按格号给出本机背包里的物品键。
    /// 联机时只把意图发给服务端并返回 `None`，结论走聊天栏；单机就地按同一份翻译执行。
    pub fn player_intent(
        &mut self,
        system: &str,
        verb: &str,
        arg: &str,
        held: impl Fn(u16) -> Option<String>,
    ) -> Result<Option<Vec<u8>>, String> {
        if self.remote_edits.is_some() {
            self.push_remote_use(crate::RemoteCmd::Intent {
                system: system.into(),
                verb: verb.into(),
                arg: arg.into(),
            });
            return Ok(None);
        }
        let (target, text) = mw_packs::translate_intent(system, verb, arg, held)?;
        self.site_system_command(target, crate::actions::LOCAL_PLAYER, &text)
            .map(Some)
    }

    /// 蜂箱站点（木蜂箱或工业蜂场）当前的读数；没有站点时为 `None`。
    #[cfg(all(feature = "factory", feature = "husbandry"))]
    pub fn apiary_view(&mut self, pos: BlockPos) -> Option<mw_mod_husbandry::HusbandrySnapshot> {
        let f = self
            .dim
            .simulation
            .edit(mw_mod_machine::MACHINE_ID)?
            .factory
            .as_mut()?;
        let views = f
            .sites
            .as_ref()?
            .snapshot::<mw_mod_husbandry::ApiarySnapshot>()?;
        let key = mw_runtime::BlockPos {
            x: pos.x,
            y: pos.y,
            z: pos.z,
        };
        views.get(&key).map(|v| (**v).clone())
    }
}
