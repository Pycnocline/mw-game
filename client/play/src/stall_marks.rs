//! 世界里机器上方的停工提示：附近哪些机器没在生产、属于哪一类。
//! 只有单机（本机跑工厂线）有数据；联机时服务端的原因在机器窗口里看。

use crate::game::VoxelGame;
use mw_machine::Diagnosis;
use mw_world::BlockPos;

/// 只提示玩家附近这么远（格）以内的机器。
const RADIUS: i32 = 24;
/// 漏斗接走一件成品后，这么久（游戏毫秒）内都算产线在动。
const PRODUCT_MS: u64 = 10_000;

/// 停工的大类，宿主按类别选颜色。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StallKind {
    /// 电网没给够。
    NoPower,
    /// 缺料。
    Missing,
    /// 产物放不下。
    Blocked,
    /// 管线堵在这一格：下游收不下。
    PipeJam,
    /// 机器等级不够。
    TierTooLow,
    /// 没放料也没指定配方。
    Idle,
    /// 被开关件停机，或旁边缺控制柜、配电柜。
    Switched,
}

impl VoxelGame {
    /// 附近有机器在生产，成品也在自己往外走（管里、带上有货，或漏斗刚接走成品）：产线已经自己动起来了。
    /// 联机时本机没有机器状态，只看管里有没有货。
    pub fn line_running(&mut self) -> bool {
        let factory = self.dim.simulation.state().factory.as_ref();
        let drained = factory.is_some_and(|f| f.industry.product_flowing(PRODUCT_MS));
        if !drained && self.pipe_cargo().is_empty() {
            return false;
        }
        let at = self.player().body.pos.floor().as_ivec3();
        let center = BlockPos::new(at.x, at.y, at.z);
        let factory = self.dim.simulation.state().factory.as_ref();
        factory.is_none_or(|f| f.industry.shop.any_running_near(center, RADIUS))
    }

    /// 玩家附近停工机器的位置和类别。
    pub fn stall_marks(&self) -> Vec<(BlockPos, StallKind)> {
        let enabled = self
            .dim
            .simulation
            .revision(mw_mod_machine::MACHINE_ID)
            .is_some();
        let factory = self.dim.simulation.state().factory.as_ref();
        let Some(factory) = factory.filter(|_| enabled) else {
            return Vec::new();
        };
        let at = self.player().body.pos.floor().as_ivec3();
        let center = BlockPos::new(at.x, at.y, at.z);
        let jams = factory.industry.pipes().jammed_cells();
        let near = |p: &BlockPos| {
            p.x.abs_diff(center.x).max(p.z.abs_diff(center.z)) <= RADIUS.unsigned_abs()
                && p.y.abs_diff(center.y) <= RADIUS.unsigned_abs() / 2
        };
        factory
            .industry
            .shop
            .stalls_near(center, RADIUS)
            .into_iter()
            .filter_map(|(pos, d)| {
                let kind = match d {
                    Diagnosis::Running => return None,
                    Diagnosis::NoPower(_) => StallKind::NoPower,
                    Diagnosis::Missing(_) => StallKind::Missing,
                    Diagnosis::OutputBlocked(_)
                    | Diagnosis::FluidBlocked(_)
                    | Diagnosis::TankOccupied(_) => StallKind::Blocked,
                    Diagnosis::TierTooLow => StallKind::TierTooLow,
                    Diagnosis::NoRecipe => StallKind::Idle,
                    Diagnosis::Switched | Diagnosis::Unserved => StallKind::Switched,
                };
                Some((pos, kind))
            })
            .chain(
                jams.into_iter()
                    .filter(near)
                    .map(|p| (p, StallKind::PipeJam)),
            )
            .collect()
    }
}
