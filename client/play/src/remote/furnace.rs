//! 联机熔炉：服务端的熔炉内容与燃烧状态装进本机同一位置的熔炉，窗口读的是这份副本。

use crate::furnaces::Furnace;
use crate::VoxelGame;
use mw_mod_containers::Containers;
use mw_world::BlockPos;

impl VoxelGame {
    /// 这一格是不是熔炉方块。联机时窗口内容到了，据此选装箱子还是装熔炉。
    pub fn is_furnace_block(&self, pos: BlockPos) -> bool {
        self.dim
            .simulation
            .state()
            .base
            .furnaces
            .is_furnace(self.dim.streamer.world(), pos)
    }

    /// 联机时本机不跑模拟，窗口开着的熔炉按同一条规则往前推 `dt_ms` 毫秒，量表才会走动；
    /// 服务端内容隔一阵再来，以它为准。
    pub fn step_remote_furnace(&mut self, pos: BlockPos, dt_ms: u64) {
        let Some(base) = self
            .dim
            .simulation
            .edit(crate::base_state::FURNACES_ID)
            .map(|p| &mut p.base)
        else {
            return;
        };
        if let Some(f) = base.furnaces.peek(pos) {
            f.write()
                .unwrap_or_else(|e| e.into_inner())
                .step(&base.items, &base.recipes, dt_ms);
        }
    }

    /// 把服务端 `furnaces` v2 编码里 `pos` 处的熔炉装进本机同一位置的熔炉：四格内容与燃烧状态
    /// 整个换成服务端的。编码无法解码、该处没有熔炉或本机那一格不是熔炉时返回错误，本机熔炉保持原样。
    pub fn install_remote_furnace(&mut self, pos: BlockPos, data: &[u8]) -> Result<(), String> {
        let mut contents = Containers::new(self.chests().items().clone());
        contents.decode_furnaces(data)?;
        let remote = contents
            .get([pos.x, pos.y, pos.z])
            .filter(|c| c.is_furnace())
            .ok_or_else(|| "该处没有熔炉".to_string())?;
        let burn = remote.burn().cloned().unwrap_or_default();
        let mut next = Furnace::new();
        for (i, stack) in remote.slots().iter().enumerate() {
            next.set_slot(i, *stack, u32::MAX);
        }
        next.fuel_left_ms = burn.fuel_left_ms;
        next.fuel_max_ms = burn.fuel_max_ms;
        next.progress_ms = burn.progress_ms;
        next.duration_ms = burn.duration_ms;
        next.active_recipe = burn.recipe;
        let shared = self
            .furnace_at(pos)
            .ok_or_else(|| "该处不是熔炉".to_string())?;
        *shared.write().unwrap_or_else(|e| e.into_inner()) = next;
        Ok(())
    }
}
