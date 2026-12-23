//! 停工诊断：界面、世界提示和服务端查询共用的入口。

use super::Workshop;
use mw_machine::Diagnosis;
use mw_world::{delta, BlockPos};

impl Workshop {
    /// 该位置机器的停工诊断；没有机器为 `None`。
    pub fn diagnose(&self, pos: BlockPos) -> Option<Diagnosis> {
        self.read_machine(pos, |m| m.diagnose(self.choices.candidates(m)))
    }

    /// `center` 水平 `radius`、竖直一半距离内的机器位置。
    fn near(&self, center: BlockPos, radius: i32) -> impl Iterator<Item = BlockPos> + '_ {
        let near = move |p: &BlockPos| {
            delta(p.x, center.x)
                .unsigned_abs()
                .max(delta(p.z, center.z).unsigned_abs())
                <= radius.unsigned_abs()
                && delta(p.y, center.y).unsigned_abs() <= radius.unsigned_abs() / 2
        };
        self.factory.machines.positions().into_iter().filter(near)
    }

    /// 附近没在生产的机器，按坐标排序。
    pub fn stalls_near(&self, center: BlockPos, radius: i32) -> Vec<(BlockPos, Diagnosis)> {
        self.near(center, radius)
            .filter_map(|p| Some((p, self.diagnose(p)?)))
            .filter(|(_, d)| *d != Diagnosis::Running)
            .collect()
    }

    /// 附近改过进出面的机器和它的面设置打包值，按坐标排序。
    pub fn faces_near(&self, center: BlockPos, radius: i32) -> Vec<(BlockPos, u16)> {
        self.near(center, radius)
            .filter_map(|p| Some((p, self.read_machine(p, |m| m.faces())?)))
            .filter(|&(_, faces)| faces != 0)
            .collect()
    }

    /// 附近是否有机器正在生产。
    pub fn any_running_near(&self, center: BlockPos, radius: i32) -> bool {
        self.near(center, radius)
            .any(|p| self.diagnose(p) == Some(Diagnosis::Running))
    }
}
