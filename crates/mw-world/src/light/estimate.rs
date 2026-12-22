//! 光照还没算完的区块先用直射天光估一个亮度，供网格先上屏，不写回世界。
//!
//! 只算竖直向下的一趟，不向四周传：结果不会比真实光照亮，露天的地面和建筑则已经是最终亮度。

use std::collections::HashMap;
use std::sync::Arc;

use super::spread;
use crate::block::BlockRegistry;
use crate::chunk::Chunk;
use crate::coords::{BlockPos, ChunkPos, CHUNK_VOLUME};
use crate::light_rows::LightRows;
use crate::world::{BlockAccess, Light, World};
use crate::world_share::SharedChunk;

/// 一层 16×16 格的天光。
type Layer = [u8; 256];

/// 一列里的一个区块：高度、在待估列表里的下标（只用来挡光的没有）、内容。
type Entry = (i32, Option<usize>, Arc<Chunk>);

/// 天光穿过一个区块，`each` 按从上到下的次序收到每层下标与该层的天光。
fn descend(
    chunk: &Chunk,
    registry: &dyn BlockRegistry,
    sky: &mut Layer,
    mut each: impl FnMut(usize, &Layer),
) {
    let props: Vec<(bool, u8)> = chunk
        .palette()
        .iter()
        .map(|&id| (registry.is_opaque(id), registry.light_filter(id)))
        .collect();
    for y in (0..16).rev() {
        for (i, level) in sky.iter_mut().enumerate() {
            let (opaque, filter) = props[chunk.palette_index(y * 256 + i)];
            *level = if opaque {
                0
            } else {
                spread(*level, true, true, filter)
            };
        }
        each(y, sky);
    }
}

/// 给 `parts` 里光照还没算完的区块补上直射天光，已有的光照更亮时保留。
///
/// `above` 是这些区块正上方其余已加载的区块，次序不限。列里缺的区块视为开阔天空，
/// 与正式计算的约定相同。
pub fn estimate_sky(
    parts: &mut [SharedChunk],
    above: &[SharedChunk],
    registry: &dyn BlockRegistry,
) {
    if parts.iter().all(|p| p.lit.is_some()) {
        return;
    }
    let mut columns: HashMap<(i32, i32), Vec<Entry>> = HashMap::new();
    let mut add = |pos: ChunkPos, at: Option<usize>, chunk: &Arc<Chunk>| {
        let column = columns.entry((pos.x, pos.z)).or_default();
        column.push((pos.y, at, Arc::clone(chunk)));
    };
    for (i, p) in parts.iter().enumerate() {
        add(p.pos, Some(i), &p.chunk);
    }
    above.iter().for_each(|p| add(p.pos, None, &p.chunk));
    for column in columns.values_mut() {
        column.sort_by_key(|c| std::cmp::Reverse(c.0));
        let mut sky: Layer = [15; 256];
        let mut last = None;
        for (y, at, chunk) in column.iter() {
            if last.is_some_and(|l| l != y + 1) {
                sky = [15; 256];
            }
            last = Some(*y);
            let target = at.filter(|&i| parts[i].lit.is_none());
            let Some(i) = target else {
                descend(chunk, registry, &mut sky, |_, _| {});
                continue;
            };
            let mut cells = [0u8; CHUNK_VOLUME];
            if let Some(old) = &parts[i].light {
                cells.iter_mut().zip(old.iter()).for_each(|(c, &v)| *c = v);
            }
            descend(chunk, registry, &mut sky, |y, layer| {
                for (cell, &level) in cells[y * 256..][..256].iter_mut().zip(layer) {
                    *cell = (*cell & 15) | ((*cell >> 4).max(level) << 4);
                }
            });
            parts[i].light = Some(Arc::new(LightRows::new(&cells)));
        }
    }
}

impl World {
    /// 单格光照，区块光照还没算完时天光改用直射估值（与 [`estimate_sky`] 同一套规则）。
    ///
    /// 生物、掉落物和按亮度判断的玩法读这个：[`BlockAccess::light`] 在算完之前给的是全黑，
    /// 会和已经按估值画出来的地形对不上。
    pub fn light_or_sky(&self, pos: BlockPos, registry: &dyn BlockRegistry) -> Light {
        let mut light = self.light(pos);
        if !self.light_settled(pos.chunk()) {
            light.sky = light.sky.max(self.direct_sky(pos, registry));
        }
        light
    }

    /// 从已加载的最高处竖直照到 `pos` 的天光。缺的区块视为开阔天空。
    fn direct_sky(&self, pos: BlockPos, registry: &dyn BlockRegistry) -> u8 {
        let mut filters = Vec::new();
        let mut at = pos;
        while let Some(id) = self.block(at) {
            if registry.is_opaque(id) {
                return 0;
            }
            filters.push(registry.light_filter(id));
            at.y += 1;
        }
        filters
            .iter()
            .rev()
            .fold(15, |level, &f| spread(level, true, true, f))
    }
}
