//! 光照传播。天光与方块光各自泛洪：每走一格减 1，天光竖直向下且已满 15 时不衰减。
//! 不透明方块挡光；自身发光的方块在原地给出光源值。
//!
//! 默认实现 [`FloodLight`] 对每个脏区块重算以它为中心的 3×3×3 区块范围，
//! 范围外的光照当作固定边界。光最多传 15 格，小于区块边长，所以范围外不受影响，
//! 唯一的例外是天光竖直贯穿：范围边界上的值若变了，就把外侧区块再标为脏，逐块向下接力。
//! 结果与处理顺序无关。

use std::cmp::Reverse;
use std::collections::{BTreeMap, VecDeque};

use crate::block::{BlockId, BlockRegistry};
use crate::coords::{BlockPos, ChunkPos, Face, LocalPos, CHUNK_SIZE, CHUNK_VOLUME};
use crate::world::{BlockAccess, LightData, World};
use std::collections::BTreeSet;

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
        // 自上而下处理：上方先算好，天光向下接力时下方只需算一遍。
        let key = |c: ChunkPos| (Reverse(c.y), c.x, c.z);
        let mut pending: BTreeMap<(Reverse<i32>, i32, i32), ChunkPos> = BTreeMap::new();
        let mut changed_total = 0;
        loop {
            for c in world.take_light_dirty() {
                pending.insert(key(c), c);
            }
            let Some((_, c)) = pending.pop_first() else {
                return changed_total;
            };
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

/// 传播规则：沿方向走进一格后的光照。`filter` 是目标格的额外衰减（水等）。
fn spread(level: u8, sky: bool, down: bool, filter: u8) -> u8 {
    if level == 0 {
        0
    } else if sky && down && level == 15 {
        // 直射天光竖直向下不衰减，只扣额外的过滤。
        15 - filter.min(15)
    } else {
        level.saturating_sub(1 + filter)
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
    let props: Vec<(bool, u8, u8)> = (0..registry.len() as u16)
        .map(|i| {
            let id = BlockId(i);
            (
                registry.is_opaque(id),
                registry.emission(id),
                registry.light_filter(id),
            )
        })
        .collect();
    let mut opaque = vec![true; N3];
    let mut emit = vec![0u8; N3];
    let mut filter = vec![0u8; N3];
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
            let (o, e, f) = props.get(id.0 as usize).copied().unwrap_or((false, 0, 0));
            opaque[i] = o;
            emit[i] = e;
            filter[i] = f;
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
        seed_from_outside(world, &opaque, &filter, lv, sky, base, &loaded, &mut queue);
        flood(lv, &opaque, &filter, sky, &mut queue);
    }
    write_back(world, base_chunk, &loaded, &levels)
}

/// 已加载区块里与外部相邻的格子从外部取光。外部指范围之外，或范围内尚未加载的区块。
/// 外部区块已加载时读它保存的光照；未加载时只有上方视为开阔天空。
#[allow(clippy::too_many_arguments)]
fn seed_from_outside(
    world: &World,
    opaque: &[bool],
    filter: &[u8],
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
                let edge = |c: usize| c & 15 == 0 || c & 15 == 15;
                if !(edge(x) || edge(y) || edge(z)) || opaque[idx(x, y, z)] {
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
                    let v = spread(out, sky, f == Face::PosY, filter[idx(x, y, z)]);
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

fn flood(lv: &mut [u8], opaque: &[bool], filter: &[u8], sky: bool, queue: &mut VecDeque<usize>) {
    // 六个方向：(坐标轴, 符号)。-Y 是向下。
    const DIRS: [(usize, bool); 6] = [
        (0, true),
        (0, false),
        (1, true),
        (1, false),
        (2, true),
        (2, false),
    ];
    const STRIDE: [usize; 3] = [1, N * N, N];
    while let Some(i) = queue.pop_front() {
        let c = [i % N, i / (N * N), (i / N) % N];
        let level = lv[i];
        for (axis, positive) in DIRS {
            let at_edge = if positive {
                c[axis] == N - 1
            } else {
                c[axis] == 0
            };
            if at_edge {
                continue;
            }
            let j = if positive {
                i + STRIDE[axis]
            } else {
                i - STRIDE[axis]
            };
            let v = spread(level, sky, axis == 1 && !positive, filter[j]);
            if v > lv[j] && !opaque[j] {
                lv[j] = v;
                queue.push_back(j);
            }
        }
    }
}

/// 把结果写回已加载的区块。天光会竖直贯穿，所以范围底面上的值若有变化，
/// 下方区块也要重算；水平方向的光最多传 15 格，不会越出范围。
fn write_back(
    world: &mut World,
    base_chunk: ChunkPos,
    loaded: &[bool; 27],
    levels: &[Vec<u8>; 2],
) -> Vec<ChunkPos> {
    let mut changed = Vec::new();
    let mut below: BTreeSet<ChunkPos> = BTreeSet::new();
    for n in (0..27usize).filter(|&n| loaded[n]) {
        let cp = ChunkPos::new(
            base_chunk.x + (n % 3) as i32,
            base_chunk.y + (n / 9) as i32,
            base_chunk.z + ((n / 3) % 3) as i32,
        );
        let (ox, oy, oz) = ((n % 3) * 16, (n / 9) * 16, ((n / 3) % 3) * 16);
        let zeros = [0u8; CHUNK_VOLUME];
        let old = world.light_chunk(cp).copied().unwrap_or(zeros);
        let mut data: LightData = Box::new([0u8; CHUNK_VOLUME]);
        for (i, slot) in data.iter_mut().enumerate() {
            let p = LocalPos::from_index(i);
            let g = idx(ox + p.x as usize, oy + p.y as usize, oz + p.z as usize);
            *slot = (levels[0][g] << 4) | levels[1][g];
        }
        if oy == 0
            && (0..CHUNK_SIZE as usize * CHUNK_SIZE as usize).any(|k| {
                let i = LocalPos::new((k % 16) as u8, 0, (k / 16) as u8).index();
                old[i] != data[i]
            })
        {
            below.insert(ChunkPos::new(cp.x, cp.y - 1, cp.z));
        }
        if old != *data {
            changed.push(cp);
        }
        world.set_light_chunk(cp, data);
    }
    for c in below {
        world.mark_light_dirty(c);
    }
    changed
}
