//! 实用方块的宿主适配：升降台、弹跳垫、门铃。薄适配，规则在 `mw-mod-blocks::utility`。
//!
//! 升降台与弹跳垫按帧看玩家脚下，门铃、海绵与液位显示板走右键。保险箱与疗养垫暂未接。
//! 联机时位移照常由本机发起，服务端在位姿核对里认可升降台的跨层移动。

use crate::game::VoxelGame;
use mw_items::tools_utility_blocks_later::{bounce_land, Lift};
#[cfg(feature = "factory")]
use mw_mod_blocks::utility::FLUID_GAUGE;
use mw_mod_blocks::utility::{lift_to, pad_under, soak, BOUNCE_PAD, DESK_BELL, LIFT_PAD, SPONGE};
use mw_player::{Landing, StepReport};
use mw_world::{BlockAccess, BlockPos, BlockRegistry};

/// 升降台的本机临时状态，不进存档。
#[derive(Default)]
pub(crate) struct UtilityState {
    /// 上一帧是否按着潜行：下行只在按下的那一帧触发。
    sneaking: bool,
    /// 刚跨层的方向与游戏时刻，联机时随位姿上报。
    hopped: Option<(Lift, u64)>,
    /// 抛出去还没收回的鱼竿。
    pub(crate) cast: Option<crate::bucket_use::fishing::Cast>,
    /// 敲过几次青铜钟，以及最近敲的那口的中心。
    pub(crate) rung: (u32, [f32; 3]),
    /// 本帧右键打开的砂床，等界面取走。
    pub(crate) casting: Option<BlockPos>,
    /// 本帧档案柜给出的地图标记，等界面取走。
    pub(crate) archive_marks: Vec<(String, [i32; 3])>,
    /// 本帧右键找的村民，等界面取走。
    pub(crate) trading: Option<u64>,
    /// 下一次查附近小村的游戏时刻。
    pub(crate) hamlet_check_ms: u64,
    /// 正在变色的篝火。
    pub(crate) flames: Vec<crate::bucket_use::campfire::Burning>,
}

/// 跨层后方向随位姿上报这么久，免得被下一帧盖掉（待平衡）。
const HOP_REPORT_MS: u64 = 1000;

/// 站稳后脚底比薄板顶高出的距离，格。
const PAD_TOP: f32 = 0.25;

impl VoxelGame {
    fn feet_cell(&self) -> BlockPos {
        let p = self.player.body.pos;
        BlockPos::new(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32)
    }

    /// 每帧玩家更新后：踩着升降台时，跳跃上行、潜行下行到同一纵列最近的另一块。
    pub(crate) fn tick_lift(&mut self, report: &StepReport) {
        let sneak = self.player.body.crouching;
        let pressed = sneak && !self.utility.sneaking;
        self.utility.sneaking = sneak;
        let dir = match (report.jumped, pressed) {
            (true, _) => Lift::Up,
            (_, true) => Lift::Down,
            _ => return,
        };
        let reg = self.registry.clone();
        let world = self.dim.streamer.world();
        let Some(pad) = pad_under(world, &*reg, self.feet_cell(), LIFT_PAD) else {
            return;
        };
        if let Some(y) = lift_to(world, &*reg, pad, dir) {
            let at = self.player.body.pos;
            let to = glam::DVec3::new(at.x, f64::from(y as f32 + PAD_TOP), at.z);
            // 联机局不走管理传送：位置随下一次上报由服务端按升降台规则核对。
            if self.remote_edits.is_some() {
                self.utility.hopped = Some((dir, self.dim.simulation.now_ms()));
                self.player.teleport(to);
            } else {
                self.teleport(to);
            }
        }
    }

    /// 联机上报用：刚跨层时是 `Some(true)` 上行、`Some(false)` 下行。
    pub fn lift_report(&self) -> Option<bool> {
        let (dir, at) = self.utility.hopped?;
        let age = self.dim.simulation.now_ms().saturating_sub(at);
        (age < HOP_REPORT_MS).then_some(dir == Lift::Up)
    }

    /// 落地时踩着弹跳垫：免坠落伤害并弹起（潜行时穿过，照常受伤）。返回是否弹起。
    pub(crate) fn bounce_on_pad(&mut self, _landing: &Landing) -> bool {
        let reg = self.registry.clone();
        let world = self.dim.streamer.world();
        if pad_under(world, &*reg, self.feet_cell(), BOUNCE_PAD).is_none() {
            return false;
        }
        let Some(b) = bounce_land(self.player.body.crouching) else {
            return false;
        };
        // 水平速度保持不变，只改竖直速度：v = sqrt(2 g h)，多留 0.2 格余量抵消离散步长。
        let h = b.rise as f32 + 0.2;
        self.player.body.vel.y = (2.0 * self.player.cfg.gravity * h).sqrt();
        b.fall_damage_free
    }
}

impl VoxelGame {
    /// 液位显示板读的储罐：六个邻格里第一个。
    #[cfg(feature = "factory")]
    pub(crate) fn gauge_target(&self, at: BlockPos) -> Option<BlockPos> {
        let gauge = self.block(at).and_then(|id| self.registry.def(id))?;
        if gauge.name.strip_prefix("base:") != Some(FLUID_GAUGE) {
            return None;
        }
        [
            [0, -1, 0],
            [1, 0, 0],
            [-1, 0, 0],
            [0, 0, 1],
            [0, 0, -1],
            [0, 1, 0],
        ]
        .into_iter()
        .map(|d| at.offset(d))
        .find(|&p| self.is_tank_at(p))
    }

    /// 右键干海绵：吸走周围水源。
    fn use_sponge(&mut self, at: BlockPos) -> bool {
        let reg = self.registry.clone();
        let world = self.dim.streamer.world();
        let name_at = |p| {
            world
                .block(p)
                .and_then(|id| reg.def(id).map(|d| d.name.clone()))
        };
        let Some(writes) = soak(&name_at, at) else {
            return false;
        };
        for (p, name) in writes {
            if let Some(id) = reg.lookup(&name) {
                self.dim.streamer.world_mut().set_block_with(p, id, &*reg);
                self.dim.streamer.mark_interactive(p);
            }
        }
        true
    }

    /// 右键门铃（发声）或干海绵（吸水）；有响应返回真。
    pub(crate) fn use_utility(&mut self, at: BlockPos, notes: &mut Vec<String>) -> bool {
        let Some(name) = self
            .dim
            .streamer
            .world()
            .block(at)
            .and_then(|id| self.registry.def(id).map(|d| d.name.clone()))
        else {
            return false;
        };
        match name.strip_prefix("base:") {
            Some(DESK_BELL) => {
                // 短脉冲输出要信号接口，现在只发声提示。
                notes.push(crate::i18n::tr("play.utility.bell"));
                true
            }
            Some(SPONGE) => self.use_sponge(at),
            _ => false,
        }
    }
}
