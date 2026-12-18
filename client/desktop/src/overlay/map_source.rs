//! 把体素世界适配成地图的数据来源：从上往下找每一列的地表。

use mw_map::{color_of, Column, MapSource};
use mw_play::VoxelGame;
use mw_world::{BlockPos, BlockRegistry, AIR};

pub struct WorldColumns<'a>(pub &'a VoxelGame);

/// 往下找的最大高度范围。
const UP: i32 = 80;
const DOWN: i32 = 160;

impl MapSource for WorldColumns<'_> {
    fn column(&self, x: i32, z: i32, near_y: i32) -> Option<Column> {
        let game = self.0;
        let reg = game.registry();
        let mut y = near_y + UP;
        let floor = near_y - DOWN;
        while y >= floor {
            let Some(b) = game.block(BlockPos::new(x, y, z)) else {
                // 这一格所在区块没加载，整块跳过。
                y = y.div_euclid(16) * 16 - 1;
                continue;
            };
            let def = match if b == AIR { None } else { reg.def(b) } {
                Some(d) if d.solid || d.liquid => d,
                _ => {
                    y -= 1;
                    continue;
                }
            };
            if !def.liquid {
                return Some(Column {
                    height: y,
                    color: color_of(&def.name),
                    water: 0,
                });
            }
            let mut depth = 0u8;
            let mut bed = (y, color_of(&def.name));
            let mut yy = y;
            while depth < 40 {
                yy -= 1;
                match game.block(BlockPos::new(x, yy, z)).and_then(|b| reg.def(b)) {
                    Some(d) if d.liquid => depth += 1,
                    Some(d) => {
                        bed = (yy, color_of(&d.name));
                        break;
                    }
                    None => break,
                }
            }
            return Some(Column {
                height: bed.0,
                color: bed.1,
                water: depth.saturating_add(1),
            });
        }
        // 范围内全是空气或没加载，这一列不记录。
        None
    }
}
