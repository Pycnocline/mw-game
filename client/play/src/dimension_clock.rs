//! 停放维度按唯一的全局游戏时钟推进（`docs/design/foundation/dimensions.md` 第 7 节）。
//!
//! 活动实例的模拟时钟就是全局时钟。每帧之后，停放实例把自己的模拟追到同一时刻：
//! 只跑与空间无关的回调（工业、熔炉、农畜与流体田结算），区块流式、下落、散落物、战斗
//! 与生物都不动。追赶不降频：落后多少按真实毫秒数一次或分片推进，预算只限制每帧最多
//! 推几片，没推完的落后量留到下一帧，不丢时间。存档与换维前一次追平，保证同一时刻落盘或接手。

use crate::dimension::DimensionInstance;
use crate::game::VoxelGame;
use crate::production::Frame;
use crate::step_times::StepTimes;
use mw_runtime::Stage;
use mw_worldgen::dimension::DimensionId;
use std::time::Duration;

/// 单片追赶的最长游戏时长，毫秒。
pub(crate) const CATCH_UP_SLICE_MS: u64 = 60_000;
/// 每帧每个停放维度最多推进的片数。
pub(crate) const CATCH_UP_SLICES_PER_FRAME: u32 = 8;

/// 停放维度只运行这些回调：与区块可见性和玩家无关的生产结算。
fn runs_when_parked(id: &str, stage: Stage) -> bool {
    use crate::base_state::FURNACES_ID;
    use crate::pack::PACKS_ID;
    match stage {
        Stage::Sim => {
            #[cfg(feature = "factory")]
            if id == mw_mod_machine::MACHINE_ID {
                return true;
            }
            id == FURNACES_ID || id == PACKS_ID
        }
        Stage::PreSim => {
            #[cfg(feature = "factory")]
            if id == mw_mod_fluidfield::FLUIDFIELD_ID {
                return true;
            }
            false
        }
        _ => false,
    }
}

impl VoxelGame {
    /// 全局游戏时钟：活动实例的模拟时刻，毫秒。
    pub fn global_time_ms(&self) -> u64 {
        self.dim.simulation.now_ms()
    }

    /// 让每个停放维度追上全局时钟。`budget` 是每个维度最多推进的片数，`None` 不设上限。
    pub(crate) fn catch_up_parked(&mut self, budget: Option<u32>) {
        let target = self.dim.simulation.now_ms();
        let sky = self.sky_senses();
        let (registry, player, bindings, phys_registry) =
            (&self.registry, &self.player, &self.bindings, &self.physics);
        for (_, inst) in self.dims.parked_mut() {
            catch_up(inst, target, budget, |inst, ms| {
                // 与活动维度一样，电路先走，机器和漏斗再读它。
                let to = inst.simulation.now_ms() + ms;
                inst.circuit
                    .advance_parked(&mut inst.simulation, to, sky.clone());
                let mut times = StepTimes::default();
                let mut notices = Vec::new();
                let mut frame = Frame {
                    streamer: &mut inst.streamer,
                    registry,
                    player,
                    bindings,
                    physics: &mut inst.physics,
                    phys_registry,
                    survival: None,
                    events: &[],
                    terrain_events: &[],
                    dt: 0.0,
                    eye: glam::Vec3::ZERO,
                    sim_range: None,
                    decks: Vec::new(),
                    action: None,
                    target: None,
                    pressed: false,
                    drops: Vec::new(),
                    requests: Vec::new(),
                    results: Vec::new(),
                    rider: None,
                    #[cfg(feature = "factory")]
                    vacuum_enabled: false,
                    #[cfg(feature = "factory")]
                    vacuum_changed: false,
                    #[cfg(feature = "factory")]
                    industry_pool: self.industry_pool.as_ref(),
                    times: &mut times,
                    notices: &mut notices,
                };
                inst.simulation.advance_where(
                    Duration::from_millis(ms),
                    &mut frame,
                    runs_when_parked,
                );
            });
        }
    }

    /// 每帧结算末尾调用：停放维度按预算追赶全局时钟。
    pub(crate) fn advance_parked(&mut self) {
        if self.dims.has_parked() {
            self.catch_up_parked(Some(CATCH_UP_SLICES_PER_FRAME));
        }
    }

    /// 某个停放维度落后全局时钟多少毫秒；活动维度或未知维度为 0。
    pub fn dimension_lag_ms(&self, id: &DimensionId) -> u64 {
        let now = self.dim.simulation.now_ms();
        self.dims
            .parked_now_ms(id)
            .map_or(0, |t| now.saturating_sub(t))
    }
}

fn catch_up(
    inst: &mut DimensionInstance,
    target: u64,
    budget: Option<u32>,
    mut run: impl FnMut(&mut DimensionInstance, u64),
) {
    let mut slices = 0;
    loop {
        let now = inst.simulation.now_ms();
        if now >= target || budget.is_some_and(|b| slices >= b) {
            return;
        }
        let slice = inst.circuit.parked_slice_ms(CATCH_UP_SLICE_MS);
        run(inst, (target - now).min(slice));
        slices += 1;
    }
}
