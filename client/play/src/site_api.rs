//! 站点页的会话入口：右键站点方块、读页面内容、按按钮发站点命令。
//!
//! 这里只走单机；联机经服务端的窗口查询与 `Configure` 命令。页面内容由 `mw_packs::describe_site` 生成，蜂场等后续站点在那里登记即可。

use crate::game::VoxelGame;
use mw_packs::{describe_site, SiteAction, SitePage};
use mw_world::BlockPos;

impl VoxelGame {
    /// 单机：`p` 处站点的页面内容；那里没有带页面的站点为 `None`。
    pub fn site_page_at(&self, p: BlockPos) -> Option<SitePage> {
        let factory = self.dim.simulation.state().factory.as_ref()?;
        let sites = factory.sites.as_ref()?;
        let mut page = describe_site(sites.sim(), [p.x, p.y, p.z])?;
        page.add_stock(&factory.site_tray(p));
        Some(page)
    }

    /// 单机：按下页面按钮，向站点发命令。
    pub fn site_press(&mut self, p: BlockPos, action: &SiteAction) -> Result<(), String> {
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
