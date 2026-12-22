//! 间接光实验的装配：算每种方块的颜色与发光，把相机周围加载和改动的区块送进体素网格。

use mw_graphics::grid::{cell, Material, CELLS, SPAN};
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_lab_radiance::{Feed, Radiance};
use mw_play::{FrameOutput, VoxelGame};
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::cell::RefCell;
use std::collections::{BTreeSet, VecDeque};
use std::time::{Duration, Instant};

/// 每帧读区块最多花这么久，至少读一个。
const PER_FRAME: Duration = Duration::from_micros(300);

/// 网格只有 [`SPAN`] 个区块宽：只留中心周围这一圈，别的区块会和它们抢槽位。
fn in_window(center: [i32; 3], key: [i32; 3]) -> bool {
    (0..3).all(|i| (-SPAN[i] / 2..SPAN[i] / 2).contains(&(key[i] - center[i])))
}

struct State {
    feed: Feed,
    /// 按方块编号排列的格编码。
    table: Vec<u32>,
    pending: VecDeque<[i32; 3]>,
    queued: BTreeSet<[i32; 3]>,
    /// 相机所在区块，网格窗口以它为中心。
    center: [i32; 3],
    /// 已经送进网格的区块。
    resident: BTreeSet<[i32; 3]>,
}

impl State {
    fn queue(&mut self, key: [i32; 3]) {
        if in_window(self.center, key) && self.queued.insert(key) {
            self.pending.push_back(key);
        }
    }

    fn drop_chunk(&mut self, key: [i32; 3]) {
        self.queued.remove(&key);
        if self.resident.remove(&key) {
            self.feed.remove(key);
        }
    }

    /// 相机换了区块：撤掉出窗口的，补上进窗口的。
    fn recenter(&mut self, game: &VoxelGame) {
        let center = chunk_of(game);
        if center == self.center {
            return;
        }
        self.center = center;
        let gone: Vec<_> = self
            .resident
            .iter()
            .filter(|&&k| !in_window(center, k))
            .copied()
            .collect();
        for key in gone {
            self.drop_chunk(key);
        }
        for c in game.loaded_chunks() {
            let key = [c.x, c.y, c.z];
            if !self.resident.contains(&key) {
                self.queue(key);
            }
        }
    }
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn chunk_of(game: &VoxelGame) -> [i32; 3] {
    game.player()
        .body
        .pos
        .to_array()
        .map(|v| (v.floor() as i32).div_euclid(16))
}

/// 一层贴图里不透明像素的平均色。
fn average(tiles: &TileSet, layer: usize) -> [u8; 3] {
    let mut sum = [0u64; 3];
    let mut count = 0;
    for pixel in tiles
        .layers
        .get(layer)
        .into_iter()
        .flat_map(|l| l.chunks(4))
    {
        if pixel[3] > 127 {
            count += 1;
            for (total, &v) in sum.iter_mut().zip(pixel) {
                *total += u64::from(v);
            }
        }
    }
    sum.map(|v| (v / count.max(1)) as u8)
}

/// 按方块编号排列的格编码和材质表。整格不透明方块按顶面颜色进网格，发光方块按灯色进，
/// 其余当空气。材质编号是方块编号加一，0 留给空气。
fn table(game: &VoxelGame) -> (Vec<u32>, Vec<Material>) {
    let blocks = game.tile_blocks();
    let (tiles, _) = crate::voxel_pack::tiles(&blocks, &game.tile_names());
    let registry = game.registry();
    let mut cells = vec![0; registry.len()];
    let mut materials = vec![Material::default(); registry.len() + 1];
    for (name, faces) in &blocks {
        let Some(id) = registry.lookup(name) else {
            continue;
        };
        let Some(def) = registry.def(id) else {
            continue;
        };
        let material = if def.emission > 0 {
            Material {
                albedo: def.emission_color,
                emission: def.emission,
            }
        } else if def.opaque && def.visible {
            Material {
                albedo: average(&tiles, usize::from(faces[2])),
                emission: 0,
            }
        } else {
            continue;
        };
        let Ok(number) = u16::try_from(id.0 + 1) else {
            continue;
        };
        cells[id.0 as usize] = cell(number, 0, 0);
        materials[usize::from(number)] = material;
    }
    (cells, materials)
}

/// 装上或撤掉间接光。已经装着就不动。
pub fn apply(on: bool, gpu: &mut Renderer, game: &VoxelGame) -> Result<(), String> {
    STATE.with_borrow_mut(|state| {
        if !on {
            gpu.remove_scene_effect(mw_lab_radiance::ID);
            *state = None;
            return Ok(());
        }
        if state.is_some() {
            return Ok(());
        }
        let feed = Feed::default();
        let own = feed.clone();
        gpu.set_scene_effect(mw_lab_radiance::ID, |device| {
            Box::new(Radiance::new(device, own))
        })?;
        let (table, materials) = table(game);
        feed.set_materials(materials);
        let mut new = State {
            feed,
            table,
            pending: VecDeque::new(),
            queued: BTreeSet::new(),
            center: chunk_of(game),
            resident: BTreeSet::new(),
        };
        for c in game.loaded_chunks() {
            new.queue([c.x, c.y, c.z]);
        }
        *state = Some(new);
        Ok(())
    })
}

fn read(game: &VoxelGame, table: &[u32], key: [i32; 3]) -> Option<Box<[u32; CELLS]>> {
    let [ox, oy, oz] = key.map(|v| v * 16);
    let mut cells = Box::new([0; CELLS]);
    for (i, out) in cells.iter_mut().enumerate() {
        let i = i as i32;
        let at = BlockPos::new(ox + i % 16, oy + i / 256, oz + i / 16 % 16);
        let BlockId(id) = game.block(at)?;
        *out = table.get(id as usize).copied().unwrap_or(0);
    }
    Some(cells)
}

/// 每帧在网格上传之前调用：有新网格的区块重读，卸载的清掉。
pub fn chunks(out: &FrameOutput, game: &VoxelGame) {
    STATE.with_borrow_mut(|state| {
        let Some(state) = state else {
            return;
        };
        for &key in &out.removed {
            state.drop_chunk(key);
        }
        state.recenter(game);
        for mesh in &out.meshes {
            state.queue(mesh.key);
        }
        let start = Instant::now();
        while let Some(key) = state.pending.pop_front() {
            if !state.queued.remove(&key) {
                continue;
            }
            if let Some(cells) = read(game, &state.table, key) {
                state.feed.set(key, cells);
                state.resident.insert(key);
            }
            if start.elapsed() >= PER_FRAME {
                break;
            }
        }
    });
}

/// 还有区块等着送进网格。离屏截图要等它清空。
pub fn busy() -> bool {
    STATE.with_borrow(|state| state.as_ref().is_some_and(|s| !s.pending.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_in_the_window_never_share_a_slot() {
        let center = [3, -1, 40];
        let mut slots = BTreeSet::new();
        let mut inside = 0;
        for x in -20..20 {
            for y in -8..8 {
                for z in 20..60 {
                    if in_window(center, [x, y, z]) {
                        inside += 1;
                        slots.insert(mw_graphics::grid::slot([x, y, z]));
                    }
                }
            }
        }
        assert_eq!(inside, 16 * 8 * 16);
        assert_eq!(slots.len(), inside);
    }
}
