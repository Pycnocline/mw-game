//! 照厂房图纸搭：查放下的终端能用哪些图纸、还缺什么，再把缺的格子交给一键搭建的队列。
//!
//! 图纸本身在 `mw_factory_host::HallPrint`，铺放和运料在 `megabuild`，这里只接本地世界。

use crate::game::VoxelGame;
use mw_construct::BuildPlan;
use mw_factory_host::{hall_prints_of, hall_turn, HallPlan, HallPrint};
use mw_world::{BlockPos, BlockRegistry};

/// 站点页上图纸按钮的前缀，后接图纸的稳定键。
const PRINT_KEY: &str = "print_";

/// 页面按钮的键对应哪张图纸。
pub fn parse_print(key: &str) -> Option<&str> {
    key.strip_prefix(PRINT_KEY)
}

impl VoxelGame {
    /// `terminal` 处的终端能用的图纸；那里不是厂房终端时为空。
    pub fn hall_prints(&self, terminal: BlockPos) -> Vec<&'static HallPrint> {
        let block = self.block(terminal).and_then(|b| self.registry.def(b));
        let prints = block.map(|d| hall_prints_of(&d.name).map(|(_, p)| p).collect());
        prints.unwrap_or_default()
    }

    /// 让厂房铺在玩家面前要转几个直角。
    pub fn hall_turn(&self) -> u8 {
        hall_turn(self.player.look.yaw)
    }

    /// 图纸 `id` 摆在 `terminal`、转 `turn` 个直角后还差什么；终端不对或没有这张图纸返回 `None`。
    pub fn hall_plan(&self, terminal: BlockPos, id: &str, turn: u8) -> Option<HallPlan> {
        let print = self
            .hall_prints(terminal)
            .into_iter()
            .find(|p| p.id == id)?;
        print.plan(&*self.registry, terminal, turn, |p| self.block(p))
    }

    /// 联机：请服务端照图纸开工，结果从公告里来。单机或那里不能用这张图纸时返回 `false`。
    pub fn request_hall(&mut self, terminal: BlockPos, id: &str, turn: u8) -> bool {
        let block = self.block(terminal).and_then(|b| self.registry.def(b));
        let print = block.and_then(|d| hall_prints_of(&d.name).find(|(_, p)| p.id == id));
        let Some((print, _)) = print else {
            return false;
        };
        let post = [terminal.x, terminal.y, terminal.z];
        self.request_crew(post, mw_crew::Order::Raise { print, turn })
    }

    /// 照图纸开工，返回要放的格数；有挡着的格子就不开工，返回 `Err(格数)`。
    /// `depot` 是生存模式供料的工程仓，`None` 是创造模式直接铺。
    pub fn hall_raise(
        &mut self,
        terminal: BlockPos,
        id: &str,
        turn: u8,
        depot: Option<[i32; 3]>,
    ) -> Result<usize, usize> {
        let Some(plan) = self.hall_plan(terminal, id, turn) else {
            return Ok(0);
        };
        if plan.blocked > 0 {
            return Err(plan.blocked);
        }
        Ok(self.megabuild_queue(BuildPlan::new(plan.gaps()), depot))
    }
}
