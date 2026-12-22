//! 机位旁边要现搭的东西：地下小室、水池和树林。地图生成怎么改，这几处都不变。

use glam::Vec3;
use mw_play::VoxelGame;
use mw_world::{BlockId, BlockPos, BlockRegistry};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Build {
    Cave,
    Pool,
    Grove,
}

/// 平台半边长。
const HALF: i32 = 20;

/// 以站立的格子为中心搭好。重复调用结果相同：离开后区块可能被卸载，每次到位都要重搭。
pub(super) fn build(game: &mut VoxelGame, feet: Vec3, what: Build) -> Result<(), String> {
    let at = feet.floor().as_ivec3();
    let id = |game: &VoxelGame, name: &str| {
        let found = game.registry().lookup(name);
        found.ok_or(format!("没有方块 {name}"))
    };
    let put = |game: &mut VoxelGame, x: i32, y: i32, z: i32, id: BlockId| {
        let p = BlockPos::new(at.x + x, at.y + y, at.z + z);
        if game.block(p) != Some(id) {
            game.set_block(p, id);
        }
    };
    match what {
        Build::Cave => {
            let air = id(game, "base:air")?;
            for (x, z) in square(2) {
                for y in 0..3 {
                    if (x, y, z) != (0, 0, -2) {
                        put(game, x, y, z, air);
                    }
                }
            }
            let torch = id(game, "base:torch_floor")?;
            put(game, 0, 0, -2, torch);
        }
        Build::Pool => {
            let (grass, water) = (id(game, "base:grass")?, id(game, "base:water")?);
            for (x, z) in square(HALF) {
                put(game, x, -3, z, grass);
                // 自己站的这一小块和四周的边是岸。
                let shore = x.abs() == HALF || z.abs() == HALF || (x.abs() < 2 && z.abs() < 2);
                let fill = if shore { grass } else { water };
                put(game, x, -2, z, fill);
                put(game, x, -1, z, fill);
            }
        }
        Build::Grove => {
            let grass = id(game, "base:grass")?;
            let (log, leaves) = (id(game, "base:log")?, id(game, "base:leaves")?);
            for (x, z) in square(HALF) {
                put(game, x, -1, z, grass);
                // 每 5 格一棵，错开半步，中间留出站的地方。
                let trunk = x.rem_euclid(5) == 2 && z.rem_euclid(5) == 2;
                for y in 0..4 {
                    if trunk {
                        put(game, x, y, z, log);
                    }
                }
                let gap = x.rem_euclid(5) == 0 && z.rem_euclid(5) == 0;
                for y in 3..6 {
                    let on_trunk = trunk && y == 3;
                    if !gap && !on_trunk {
                        put(game, x, y, z, leaves);
                    }
                }
            }
        }
    }
    Ok(())
}

fn square(half: i32) -> impl Iterator<Item = (i32, i32)> {
    (-half..=half).flat_map(move |x| (-half..=half).map(move |z| (x, z)))
}
