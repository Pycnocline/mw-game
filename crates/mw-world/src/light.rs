//! 光照传播。天光与方块光各自泛洪：每走一格减 1，天光竖直向下且已满 15 时不衰减。
//! 不透明方块挡光；自身发光的方块在原地给出光源值。
//!
//! 默认实现 [`FloodLight`] 对每个脏区块重算以它为中心的 3×3×3 区块范围，
//! 范围外的光照当作固定边界。光最多传 15 格，小于区块边长，所以范围外不受影响，
//! 唯一的例外是天光竖直贯穿：范围边界上的值若变了，就把外侧区块再标为脏，逐块向下接力。
//! 结果与处理顺序无关。

use std::collections::VecDeque;

use crate::block::BlockRegistry;
use crate::coords::{BlockPos, ChunkPos, Face, LocalPos, CHUNK_SIZE, CHUNK_VOLUME};
use crate::world::{BlockAccess, LightData, World};

/// 光照引擎接口，可换成更快的增量实现。
pub trait LightEngine {
    /// 处理世界里所有待算光照的区块，并把光照有变的区块及其邻居标为待重建网格。
    /// 返回光照实际变化的区块数。
    fn update(&self, world: &mut World, registry: &dyn BlockRegistry) -> usize;
}

/// 区块范围边长（格）：中心区块加两侧各一个。
const N: usize = 3 * CHUNK_SIZE as usize;
const N3: usize = N * N * N;

fn idx(x: usize, y: usize, z: usize) -> usize {
    (y * N + z) * N + x
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FloodLight;

impl LightEngine for FloodLight {
    fn update(&self, world: &mut World, registry: &dyn BlockRegistry) -> usize {
        let mut changed_total = 0;
        loop {
            let dirty = world.take_light_dirty();
            if dirty.is_empty() {
                return changed_total;
            }
            for c in dirty {
                if !world.is_loaded(c) {
                    continue;
                }
                for ch in relight_region(world, registry, c) {
                    changed_total += 1;
                    world.mark_mesh_dirty(ch);
                    Face::ALL
                        .iter()
                        .for_each(|&f| world.mark_mesh_dirty(ch.neighbor(f)));
                }
            }
        }
    }
}

/// 传播规则：沿方向走一格后的光照。
fn spread(level: u8, sky: bool, down: bool) -> u8 {
    if level == 0 {
        0
    } else if sky && down && level == 15 {
        15
    } else {
        level - 1
    }
}

/// 重算 `center` 周围的 3×3×3 区块，返回光照改变的区块。
fn relight_region(
    world: &mut World,
    registry: &dyn BlockRegistry,
    center: ChunkPos,
) -> Vec<ChunkPos> {
    let base_chunk = ChunkPos::new(center.x - 1, center.y - 1, center.z - 1);
    let base = base_chunk.origin();
    let mut opaque = vec![true; N3];
    let mut emit = vec![0u8; N3];
    let mut loaded = [false; 27];
    for (n, is_loaded) in loaded.iter_mut().enumerate() {
        let cp = ChunkPos::new(
            base_chunk.x + (n % 3) as i32,
            base_chunk.y + (n / 9) as i32,
            base_chunk.z + ((n / 3) % 3) as i32,
        );
        let Some(chunk) = world.chunk(cp) else {
            continue;
        };
        *is_loaded = true;
        let (ox, oy, oz) = ((n % 3) * 16, (n / 9) * 16, ((n / 3) % 3) * 16);
        for (p, id) in chunk.iter() {
            let i = idx(ox + p.x as usize, oy + p.y as usize, oz + p.z as usize);
            opaque[i] = registry.is_opaque(id);
            emit[i] = registry.emission(id);
        }
    }
    let mut levels = [vec![0u8; N3], vec![0u8; N3]]; // 0 天光，1 方块光
    for (ch, lv) in levels.iter_mut().enumerate() {
        let sky = ch == 0;
        let mut queue = VecDeque::new();
        if !sky {
            for i in (0..N3).filter(|&i| emit[i] > 0) {
                lv[i] = emit[i];
                queue.push_back(i);
            }
        }
        seed_from_outside(world, &opaque, lv, sky, base, &loaded, &mut queue);
        flood(lv, &opaque, sky, &mut queue);
    }
    write_back(world, base_chunk, &loaded, &levels, base)
}

/// 已加载区块里与外部相邻的格子从外部取光。外部指范围之外，或范围内尚未加载的区块。
/// 外部区块已加载时读它保存的光照；未加载时只有上方视为开阔天空。
fn seed_from_outside(
    world: &World,
    opaque: &[bool],
    lv: &mut [u8],
    sky: bool,
    base: BlockPos,
    loaded: &[bool; 27],
    queue: &mut VecDeque<usize>,
) {
    let chunk_loaded = |x: i32, y: i32, z: i32| {
        let inside = [x, y, z].iter().all(|v| (0..N as i32).contains(v));
        inside.then(|| loaded[(x / 16 + (y / 16) * 9 + (z / 16) * 3) as usize])
    };
    for y in 0..N {
        for z in 0..N {
            for x in 0..N {
                if opaque[idx(x, y, z)] {
                    continue;
                }
                for f in Face::ALL {
                    let n = f.normal();
                    let (ox, oy, oz) = (x as i32 + n[0], y as i32 + n[1], z as i32 + n[2]);
                    if chunk_loaded(ox, oy, oz) == Some(true) {
                        continue;
                    }
                    let p = base.offset([ox, oy, oz]);
                    let out = if world.is_loaded(p.chunk()) {
                        let l = world.light(p);
                        if sky {
                            l.sky
                        } else {
                            l.block
                        }
                    } else if sky && f == Face::PosY {
                        15
                    } else {
                        0
                    };
                    let v = spread(out, sky, f == Face::PosY);
                    let i = idx(x, y, z);
                    if v > lv[i] {
                        lv[i] = v;
                        queue.push_back(i);
                    }
                }
            }
        }
    }
}

fn flood(lv: &mut [u8], opaque: &[bool], sky: bool, queue: &mut VecDeque<usize>) {
    while let Some(i) = queue.pop_front() {
        let (x, z, y) = (i % N, (i / N) % N, i / (N * N));
        for f in Face::ALL {
            let n = f.normal();
            let (nx, ny, nz) = (x as i32 + n[0], y as i32 + n[1], z as i32 + n[2]);
            if ![nx, ny, nz].iter().all(|v| (0..N as i32).contains(v)) {
                continue;
            }
            let j = idx(nx as usize, ny as usize, nz as usize);
            let v = spread(lv[i], sky, f == Face::NegY);
            if !opaque[j] && v > lv[j] {
                lv[j] = v;
                queue.push_back(j);
            }
        }
    }
}

/// 把结果写回已加载的区块。表面格子若有变化，外侧区块也要重算（天光向下接力）。
fn write_back(
    world: &mut World,
    base_chunk: ChunkPos,
    loaded: &[bool; 27],
    levels: &[Vec<u8>; 2],
    base: BlockPos,
) -> Vec<ChunkPos> {
    let mut changed = Vec::new();
    let mut surface_changed: Vec<BlockPos> = Vec::new();
    for n in (0..27usize).filter(|&n| loaded[n]) {
        let cp = ChunkPos::new(
            base_chunk.x + (n % 3) as i32,
            base_chunk.y + (n / 9) as i32,
            base_chunk.z + ((n / 3) % 3) as i32,
        );
        let (ox, oy, oz) = ((n % 3) * 16, (n / 9) * 16, ((n / 3) % 3) * 16);
        let old = world.light_chunk(cp).copied();
        let mut data: LightData = Box::new([0u8; CHUNK_VOLUME]);
        for i in 0..CHUNK_VOLUME {
            let p = LocalPos::from_index(i);
            let g = idx(ox + p.x as usize, oy + p.y as usize, oz + p.z as usize);
            let v = (levels[0][g] << 4) | levels[1][g];
            data[i] = v;
            let on_surface = [ox + p.x as usize, oy + p.y as usize, oz + p.z as usize]
                .iter()
                .any(|&c| c == 0 || c == N - 1);
            if on_surface && old.is_none_or(|o| o[i] != v) {
                surface_changed.push(base.offset([
                    (ox + p.x as usize) as i32,
                    (oy + p.y as usize) as i32,
                    (oz + p.z as usize) as i32,
                ]));
            }
        }
        if old.is_none_or(|o| o != *data) {
            changed.push(cp);
        }
        world.set_light_chunk(cp, data);
    }
    for p in surface_changed {
        for f in Face::ALL {
            let q = p.neighbor(f);
            let rel = [q.x - base.x, q.y - base.y, q.z - base.z];
            if rel.iter().any(|&c| !(0..N as i32).contains(&c)) {
                world.mark_light_dirty(q.chunk());
            }
        }
    }
    changed
}
