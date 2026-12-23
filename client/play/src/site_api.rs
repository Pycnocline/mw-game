//! 站点页的会话入口：右键站点方块、读页面内容、按按钮发站点命令。
//!
//! 这里只走单机；联机经服务端的窗口查询与 `Configure` 命令。页面内容由 `mw_packs::describe_site` 生成，蜂场等后续站点在那里登记即可。

use crate::game::VoxelGame;
use mw_packs::{
    describe_site, dock_page, endgame_page, lone_page, part_page, piece_page, plant_page,
    station_page, SiteAction, SitePage, SiteValue,
};
use mw_world::{BlockPos, BlockRegistry};

/// 站点页里货品的显示名：物品查物品表，流体查语言表，都没有时用稳定键。
pub fn goods_name(items: &mw_items::ItemRegistry, value: &SiteValue) -> Option<String> {
    match value {
        SiteValue::Item(key) => Some(crate::look_factory::item_name(items, key)),
        SiteValue::Fluid(key) => {
            Some(crate::look_factory::fluid_name(key).unwrap_or_else(|| key.clone()))
        }
        _ => None,
    }
}

impl VoxelGame {
    /// 单机：`p` 处站点的页面内容；那里没有带页面的站点为 `None`。
    pub fn site_page_at(&self, p: BlockPos) -> Option<SitePage> {
        let factory = self.dim.simulation.state().factory.as_ref()?;
        if let Some(view) = factory.plant_view(p) {
            let short = factory.plant_short(&view);
            return Some(plant_page(&view, short, &factory.plant_prints(p)));
        }
        if let Some(view) = factory.dock_view(p) {
            return Some(dock_page(p, &view, |id| factory.item_key(id)));
        }
        let block = self.block(p).and_then(|id| self.registry.def(id));
        if let Some(hosts) = block.and_then(|d| factory.lone_piece(p, &d.name)) {
            return Some(lone_page(&hosts));
        }
        if let Some(view) = factory.plant_piece(p) {
            return Some(piece_page(&view, |res| factory.res_key(res)));
        }
        if let Some(view) = factory.endgame_view(p) {
            return Some(endgame_page(&view));
        }
        let local = crate::actions::LOCAL_PLAYER;
        let world = self.dim.streamer.world();
        if let Some(view) = factory.part_view(world, p) {
            return Some(part_page(&view));
        }
        if let Some(view) = factory.station_view(world, p, |at| self.locks().allows(at, local)) {
            return Some(station_page(&view));
        }
        let sites = factory.sites.as_ref()?;
        let mut page = describe_site(sites.sim(), [p.x, p.y, p.z])?;
        page.add_stock(&factory.site_tray(p));
        Some(page)
    }

    /// 单机：按下页面按钮，向站点发命令。
    pub fn site_press(&mut self, p: BlockPos, action: &SiteAction) -> Result<(), String> {
        let edit = self.dim.simulation.edit(mw_mod_machine::MACHINE_ID);
        if let Some(factory) = edit.and_then(|s| s.factory.as_mut()) {
            if factory.press_endgame(p, &action.key) {
                return Ok(());
            }
        }
        let sites = self
            .dim
            .simulation
            .edit(mw_mod_machine::MACHINE_ID)
            .ok_or("工厂模块已停用")?
            .factory
            .as_mut()
            .and_then(|f| f.sites.as_mut())
            .ok_or("工厂线没有装配站点")?;
        sites
            .command(&action.target, &action.op, p, &action.args)
            .map(drop)
    }
}
