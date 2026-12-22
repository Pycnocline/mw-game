//! 样板厂区搭建与核对的公用件：相对坐标、按名取方块、读写设备的发电缓冲。

use mw_play::VoxelGame;
use mw_world::{BlockPos, BlockRegistry};

pub(crate) fn off(o: BlockPos, d: [i32; 3]) -> BlockPos {
    BlockPos::new(o.x + d[0], o.y + d[1], o.z + d[2])
}

pub(crate) fn block(game: &VoxelGame, name: &str) -> Result<mw_world::BlockId, String> {
    game.registry()
        .lookup(&format!("base:{name}"))
        .ok_or(format!("缺少方块 {name}"))
}

/// 发电缓冲合计（毫单位）：读设备两个能量口在电网里登记的发电源。
pub(crate) fn buffered(game: &mut VoxelGame, o: BlockPos, ports: &[([i32; 3], &str)]) -> u64 {
    let Some(ind) = game.industry() else {
        return 0;
    };
    ports
        .iter()
        .filter(|(_, n)| n.starts_with("port_energy"))
        .filter_map(|(d, _)| ind.shop.factory.power.site_source(off(o, *d)))
        .map(|i| ind.shop.factory.plant.grid().fuel(i))
        .sum()
}

/// 放空发电缓冲：缓冲满了不再增加，放空后才看得出还在不在发。
pub(crate) fn drain(game: &mut VoxelGame, o: BlockPos, ports: &[([i32; 3], &str)]) {
    let Some(ind) = game.industry() else {
        return;
    };
    let factory = &mut ind.shop.factory;
    for (d, _) in ports.iter().filter(|(_, n)| n.starts_with("port_energy")) {
        if let Some(i) = factory.power.site_source(off(o, *d)) {
            factory.plant.grid_mut().take_fuel(i);
        }
    }
}
