//! 方块光的色调：亮度仍由标量方块光传播决定，色调按附近发光方块的颜色加权得到。
//!
//! 这是一个可替换的简化：不沿光路逐格传色，所以隔墙的光源在亮度为 0 的地方不会染色，
//! 但墙很薄时隔墙的光源会略微影响色调。注册表里没有非白色发光方块时整套计算被跳过。

use crate::block::{BlockRegistry, WHITE};
use crate::coords::{BlockPos, ChunkPos, LocalPos, CHUNK_SIZE};
use crate::world::BlockAccess;

/// 发光方块最远照亮 15 格，所以只需看区块外 14 格（覆盖 44³ 范围）。
const REACH: i32 = 14;

/// 某个区块网格附近的发光方块。
#[derive(Clone, Debug, Default)]
pub struct TintField {
    emitters: Vec<([i32; 3], u8, [u8; 3])>,
}

impl TintField {
    /// 没有任何光色，所有位置都是白色。
    pub fn none() -> TintField {
        TintField::default()
    }

    /// 收集 `chunk` 及其外 14 格（44³）内的发光方块。注册表没有彩色光时直接返回空；
    /// 区块调色板里没有发光方块或整块为空气时直接跳过扫描。
    pub fn collect(
        world: &dyn BlockAccess,
        registry: &dyn BlockRegistry,
        chunk: ChunkPos,
    ) -> TintField {
        let mut field = TintField::none();
        if !registry.has_coloured_light() {
            return field;
        }
        let (lo, hi) = (-REACH, CHUNK_SIZE + REACH);
        for dy in -1..=1i32 {
            let y0 = (dy * CHUNK_SIZE).max(lo) - dy * CHUNK_SIZE;
            let y1 = ((dy + 1) * CHUNK_SIZE).min(hi) - dy * CHUNK_SIZE;
            for dz in -1..=1i32 {
                let z0 = (dz * CHUNK_SIZE).max(lo) - dz * CHUNK_SIZE;
                let z1 = ((dz + 1) * CHUNK_SIZE).min(hi) - dz * CHUNK_SIZE;
                for dx in -1..=1i32 {
                    let x0 = (dx * CHUNK_SIZE).max(lo) - dx * CHUNK_SIZE;
                    let x1 = ((dx + 1) * CHUNK_SIZE).min(hi) - dx * CHUNK_SIZE;
                    let cp = ChunkPos::new(chunk.x + dx, chunk.y + dy, chunk.z + dz);
                    if world.is_uniform_air(cp) {
                        continue;
                    }
                    let c_origin = cp.origin();
                    if let Some(c) = world.chunk_ref(cp) {
                        if !c.palette().iter().any(|&id| registry.emission(id) > 0) {
                            continue;
                        }
                        if let Some(id) = c.uniform() {
                            let level = registry.emission(id);
                            if level > 0 {
                                let color = registry.emission_color(id);
                                for y in y0..y1 {
                                    for z in z0..z1 {
                                        for x in x0..x1 {
                                            let p = c_origin.offset([x, y, z]);
                                            field.emitters.push(([p.x, p.y, p.z], level, color));
                                        }
                                    }
                                }
                            }
                            continue;
                        }
                        for y in y0..y1 {
                            for z in z0..z1 {
                                for x in x0..x1 {
                                    let id = c.get(LocalPos::new(x as u8, y as u8, z as u8));
                                    let level = registry.emission(id);
                                    if level > 0 {
                                        let p = c_origin.offset([x, y, z]);
                                        field.emitters.push((
                                            [p.x, p.y, p.z],
                                            level,
                                            registry.emission_color(id),
                                        ));
                                    }
                                }
                            }
                        }
                    } else {
                        for y in y0..y1 {
                            for z in z0..z1 {
                                for x in x0..x1 {
                                    let p = c_origin.offset([x, y, z]);
                                    let Some(id) = world.block(p) else { continue };
                                    let level = registry.emission(id);
                                    if level > 0 {
                                        field.emitters.push((
                                            [p.x, p.y, p.z],
                                            level,
                                            registry.emission_color(id),
                                        ));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        field
    }

    /// `pos` 处的光色：各发光方块的颜色按“剩余亮度”加权平均，再拉满到最亮通道 255。
    /// 附近没有发光方块时为白色。
    pub fn at(&self, pos: BlockPos) -> [u8; 3] {
        let (mut sum, mut total) = ([0u32; 3], 0u32);
        for &(c, level, color) in &self.emitters {
            let dist = (c[0] - pos.x).abs() + (c[1] - pos.y).abs() + (c[2] - pos.z).abs();
            let w = (level as i32 - dist).max(0) as u32;
            total += w;
            for k in 0..3 {
                sum[k] += w * color[k] as u32;
            }
        }
        if total == 0 {
            return WHITE;
        }
        let avg = sum.map(|v| v / total);
        let max = avg.iter().copied().max().unwrap_or(0).max(1);
        avg.map(|v| (v * 255 / max) as u8)
    }
}
