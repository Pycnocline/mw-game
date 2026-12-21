//! 终局收集器的产出搬运：单元里攒下的星际微粒搬进该格机器的输出缓冲。
//!
//! 单机与服务端的两个驱动入口在推进之后、读档事件之后都调用同一个函数。

use crate::FactoryState;

/// 星际微粒的物品键。
const PARTICLE: &str = "stellar_particle";

impl FactoryState {
    /// 把收集器单元已产出的微粒放进各自方块位置的机器输出缓冲，缓冲满了余下的留在单元里。
    pub(crate) fn drain_endgame(&mut self) {
        let Some(item) = self.industry.items().id(PARTICLE).map(|i| i.0) else {
            return;
        };
        let industry = &mut self.industry;
        self.endgame.drain(|pos, n| {
            let n = u32::try_from(n).unwrap_or(u32::MAX);
            // 位置上还没有机器（读档后机器晚到）时放不进，留着下次。
            industry
                .with_machine(pos, |m| m.output.insert(item, n))
                .map_or(0, u64::from)
        });
    }
}
