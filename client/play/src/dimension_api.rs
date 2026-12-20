//! 宿主上的维度入口：查询活动维度、登记并切换维度实例。

use crate::dimension::DimensionInstance;
use crate::game::VoxelGame;
use mw_worldgen::dimension::DimensionId;

/// 主维度的磁盘名。侧车文件在主维度沿用旧名，其余维度多一段它。
pub fn main_dimension_slug() -> String {
    DimensionId::main().file_slug()
}

impl VoxelGame {
    /// 当前活动维度。单维度存档恒为主维度。
    pub fn active_dimension(&self) -> &DimensionId {
        self.dims.active()
    }

    /// 当前活动维度的磁盘名（`FileSlug`），供按维度分文件的侧车数据（地图缓存、路标）取名。
    pub fn active_dimension_slug(&self) -> String {
        self.dims.active().file_slug()
    }

    /// 全部已载入的维度，按标识排序。
    pub fn dimension_ids(&self) -> Vec<DimensionId> {
        self.dims.ids()
    }

    // 额外维度的创建在第 6、7 步接入；此前只有测试调用。
    #[cfg_attr(not(test), allow(dead_code))]
    /// 登记一个停放的维度实例；标识已存在时返回错误。
    pub(crate) fn add_dimension(
        &mut self,
        id: DimensionId,
        inst: DimensionInstance,
    ) -> Result<(), String> {
        self.dims.park(id, inst)
    }

    /// 把活动维度切到 `id`：地形流、玩法状态、流体、下落与生物整体交换，
    /// 原活动维度原样停放。玩家、背包、注册表、时钟与存档目录不动。
    pub fn switch_dimension(&mut self, id: &DimensionId) -> Result<(), String> {
        self.dims.switch_to(id, &mut self.dim)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::PackConfig;
    use mw_player::FrameInput;
    use mw_stream::StreamConfig;
    use mw_world::{BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, ChunkSource};
    use std::sync::Arc;

    /// 每个区块都填同一种方块的来源，便于和主维度区分。
    struct Uniform(BlockId);
    impl ChunkSource for Uniform {
        fn generate(&self, _: ChunkPos) -> Chunk {
            Chunk::filled(self.0)
        }
    }

    fn instance_like(g: &VoxelGame, fill: BlockId) -> DimensionInstance {
        DimensionInstance::open(
            &g.registry,
            9,
            None,
            PackConfig::from_flags(false, false, false, false, false),
            Arc::new(Uniform(fill)),
            StreamConfig {
                radius_h: 1,
                radius_v: 1,
                threads: 2,
                ..StreamConfig::default()
            },
            Arc::new(|_| 0),
        )
        .expect("instance")
    }

    fn game(seed: i64) -> VoxelGame {
        let cfg = StreamConfig {
            radius_h: 1,
            radius_v: 1,
            threads: 2,
            ..StreamConfig::default()
        };
        let mut g = VoxelGame::new(seed, cfg).expect("open");
        for _ in 0..200 {
            g.frame(&FrameInput::default(), 0.0);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        g
    }

    fn nether() -> DimensionId {
        DimensionId::parse("base:nether").unwrap()
    }

    #[test]
    fn same_coordinate_is_independent_per_dimension() {
        let mut main = game(1);
        let e = main.player.camera().eye;
        let p = BlockPos::new(
            e.x.floor() as i32,
            e.y.floor() as i32 - 2,
            e.z.floor() as i32,
        );
        assert!(main.block(p).is_some(), "出生区块应已加载");
        let stone = main.registry.lookup("base:stone").expect("stone");
        let other = instance_like(&main, stone);
        main.add_dimension(nether(), other).unwrap();
        assert_eq!(main.dimension_ids().len(), 2);
        assert_eq!(main.active_dimension(), &DimensionId::main());

        let before = main.block(p).unwrap();
        let marker = main.registry.lookup("base:glass").expect("glass");
        assert_ne!(before, marker);
        main.set_block(p, marker);
        assert_eq!(main.block(p), Some(marker));

        main.switch_dimension(&nether()).unwrap();
        for _ in 0..200 {
            main.frame(&FrameInput::default(), 0.0);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(main.block(p), Some(stone), "另一维度按自己的来源生成");
        assert_eq!(main.active_dimension(), &nether());
        assert_ne!(main.block(p), Some(marker), "另一维度不应看到主维度的改动");

        main.switch_dimension(&DimensionId::main()).unwrap();
        assert_eq!(main.block(p), Some(marker), "切回后改动仍在");
    }

    #[test]
    fn unknown_or_duplicate_dimension_is_rejected() {
        let mut main = game(1);
        assert!(main.switch_dimension(&nether()).is_err());
        let dup = instance_like(&main, BlockId(1));
        assert!(main.add_dimension(DimensionId::main(), dup).is_err());
        assert_eq!(main.active_dimension(), &DimensionId::main());
    }
}
