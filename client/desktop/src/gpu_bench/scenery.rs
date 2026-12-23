//! 机位旁边要现搭的东西：地下小室、水池、树林、机器阵列和玻璃长廊。地图生成怎么改，这几处都不变。

use glam::Vec3;
use mw_play::VoxelGame;
use mw_world::{BlockId, BlockPos, BlockRegistry};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Build {
    Cave,
    Pool,
    Grove,
    Machines,
    Glass,
}

/// 平台半边长。
const HALF: i32 = 20;
/// 机器阵列要一眼望不到头，平台大一些。
const FIELD: i32 = 40;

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
        Build::Machines => {
            let grass = id(game, "base:grass")?;
            let cable = id(game, "base:cable_t3")?;
            let pipe = id(game, "base:fluid_pipe_t2")?;
            let kinds = ["generator", "crusher", "assembler", "furnace"];
            let mut machines = Vec::new();
            for kind in kinds {
                machines.push(id(game, &format!("base:{kind}"))?);
            }
            for (x, z) in square(FIELD) {
                put(game, x, -1, z, grass);
                // 南北向的走廊，自己站在里面。
                if x.abs() < 2 {
                    continue;
                }
                // 一排机器、一排线缆、一排管道；线缆和管道隔几格向机器伸一段。
                match (x.rem_euclid(3), z.rem_euclid(4)) {
                    (0, 0) => {
                        let kind = (x.div_euclid(3) + z.div_euclid(4)).rem_euclid(4);
                        put(game, x, 0, z, machines[kind as usize]);
                    }
                    (_, 1) => put(game, x, 0, z, cable),
                    (_, 3) => put(game, x, 0, z, pipe),
                    _ => {}
                }
            }
        }
        // 满屏都是玻璃，一眼要看穿五堵墙，尽头是石墙。
        Build::Glass => {
            let (grass, stone) = (id(game, "base:grass")?, id(game, "base:stone")?);
            let mut panes = Vec::new();
            for kind in PANES {
                panes.push(id(game, &format!("base:{kind}"))?);
            }
            for (x, z) in square(HALF) {
                put(game, x, -1, z, grass);
                let wall = match z {
                    _ if z == -HALF => stone,
                    -15..=-3 if z.rem_euclid(3) == 0 => panes[(-z / 3 - 1) as usize % panes.len()],
                    _ => continue,
                };
                for y in 0..12 {
                    put(game, x, y, z, wall);
                }
            }
        }
    }
    Ok(())
}

/// 玻璃长廊每隔几格一堵墙，用这些颜色轮着来。
const PANES: [&str; 4] = ["glass", "sheet_glass", "glass_blue", "sheet_glass_orange"];

fn square(half: i32) -> impl Iterator<Item = (i32, i32)> {
    (-half..=half).flat_map(move |x| (-half..=half).map(move |z| (x, z)))
}
