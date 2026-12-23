//! 将投掷和拆除转换为物理输入。
use crate::DropsSystem;
use mw_drops::DropLocation;
use mw_runtime::Coord;

/// 刚落下的物品多久后才能被捡起（秒），避免挖开方块的瞬间就吸进背包。
const FRESH_DELAY: f32 = 0.4;
/// 玩家丢出的物品的冷却，丢出去不会立刻又被吸回来。
const THROWN_DELAY: f32 = 1.6;

impl DropsSystem {
    /// 地形、机器或方块拆除后，物品在原方块中心出现。
    pub fn broken(&mut self, at: [Coord; 3], item: u32, count: u32, max: u32) {
        self.scatter(at.map(|x| x as f32 + 0.5), item, count, max, FRESH_DELAY);
    }
    /// 在指定附着空间内拆除方块后，物品留在原空间局部方块中心，不退回主世界。
    pub fn broken_in(
        &mut self,
        loc: DropLocation,
        at: [Coord; 3],
        item: u32,
        count: u32,
        max: u32,
    ) {
        self.scatter_in(
            loc,
            at.map(|x| x as f32 + 0.5),
            item,
            count,
            max,
            FRESH_DELAY,
        );
    }
    /// 按眼睛与朝向投掷，延迟拾取以免立即回到背包。
    pub fn throw(&mut self, eye: [f32; 3], forward: [f32; 3], item: u32, n: u32) {
        let mut start = std::array::from_fn(|i| eye[i] + forward[i] * 0.4);
        start[1] -= 0.2;
        let mut vel = forward.map(|v| v * 5.);
        vel[1] += 1.5;
        self.spawn(start, vel, item, n, THROWN_DELAY);
    }
}
