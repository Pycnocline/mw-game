//! 把相机周围加载和改动的区块送进渲染器的体素网格，并算好每种方块的颜色、发光和贴图。
//! 最高档的倒影和实验版的间接光共用这一份；没人要用时什么也不做。

mod lamps;

use lamps::lamp_look;
use mw_graphics::grid::{cell, GridWriter, Material, CELLS, LAMP_ONLY, LEAFY, SPAN};
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_play::{FrameOutput, VoxelGame};
use mw_world::{BlockDef, BlockRegistry, ChunkPos, Shape};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

mod queue;
use queue::Queue;

/// 每帧读区块最多花这么久，至少读一个。
const PER_FRAME: Duration = Duration::from_micros(300);

/// 网格只有 [`SPAN`] 个区块宽：只留中心周围这一圈，别的区块会和它们抢槽位。
fn in_window(center: [i32; 3], key: [i32; 3]) -> bool {
    (0..3).all(|i| (-SPAN[i] / 2..SPAN[i] / 2).contains(&(key[i] - center[i])))
}

struct State {
    /// 写进的是哪一张网格。渲染器换了新的就要从头写。
    serial: u64,
    /// 按方块编号排列的格编码。
    table: Vec<u32>,
    queue: Queue,
    /// 相机所在区块，网格窗口以它为中心。
    center: [i32; 3],
    /// 已经送进网格的区块。
    resident: BTreeSet<[i32; 3]>,
}

impl State {
    /// 排队等读。有方块却还没读到的区块先在网格里记一笔；全是空气的本来就看得穿，不用记。
    fn queue(&mut self, grid: &mut GridWriter<'_>, game: &VoxelGame, key: [i32; 3]) {
        if !in_window(self.center, key) {
            return;
        }
        let known = self.resident.contains(&key);
        let [x, y, z] = key;
        if self.queue.push(key, known) && !known && game.has_blocks(ChunkPos { x, y, z }) {
            grid.expect(key);
        }
    }

    fn drop_chunk(&mut self, grid: &mut GridWriter<'_>, key: [i32; 3]) {
        let waiting = self.queue.cancel(key);
        if self.resident.remove(&key) || waiting {
            grid.remove(key);
        }
    }

    /// 相机换了区块：撤掉出窗口的，补上进窗口的。
    fn recenter(&mut self, grid: &mut GridWriter<'_>, game: &VoxelGame) {
        let center = chunk_of(game);
        if center == self.center {
            return;
        }
        self.center = center;
        let gone: Vec<_> = (self.resident.iter().chain(self.queue.iter()))
            .filter(|&&k| !in_window(center, k))
            .copied()
            .collect();
        for key in gone {
            self.drop_chunk(grid, key);
        }
        self.queue_loaded(grid, game);
    }

    /// 已加载但还没进网格的都排上队，离相机近的先读。
    fn queue_loaded(&mut self, grid: &mut GridWriter<'_>, game: &VoxelGame) {
        for c in game.loaded_chunks() {
            let key = [c.x, c.y, c.z];
            if !self.resident.contains(&key) {
                self.queue(grid, game, key);
            }
        }
        self.queue.sort(self.center);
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

/// 一种方块在网格里怎么算：格编码里材质编号以外的标志，不进网格的为 `None`。
/// 整格不透明方块和树叶按贴图进，发光方块按灯色进，其余当空气。
fn kind(def: &BlockDef) -> Option<u32> {
    let whole = matches!(def.shape, Shape::Full);
    let plain = def.visible && whole && !def.liquid && !def.translucent;
    if def.emission > 0 {
        Some(if plain { 0 } else { LAMP_ONLY })
    } else if plain && def.opaque {
        Some(0)
    } else if plain && def.solid {
        Some(LEAFY)
    } else {
        None
    }
}

/// 按方块编号排列的格编码和材质表。材质编号是方块编号加一，0 留给空气。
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
        let Some((def, flags)) = registry.def(id).and_then(|d| Some((d, kind(d)?))) else {
            continue;
        };
        let Ok(number) = u16::try_from(id.0 + 1) else {
            continue;
        };
        cells[id.0 as usize] = cell(number, 0, 0) | flags;
        materials[usize::from(number)] = Material {
            albedo: match def.emission {
                0 => average(&tiles, usize::from(faces[2])),
                _ => def.emission_color,
            },
            emission: def.emission,
            tiles: *faces,
            lamp: (flags == LAMP_ONLY)
                .then(|| lamp_look(def, &tiles, faces[2], |id| game.tile_slot(id))),
        };
    }
    (cells, materials)
}

fn start(grid: &mut GridWriter<'_>, game: &VoxelGame) -> State {
    let (table, materials) = table(game);
    grid.set_materials(materials);
    let mut new = State {
        serial: grid.serial(),
        table,
        queue: Queue::default(),
        center: chunk_of(game),
        resident: BTreeSet::new(),
    };
    new.queue_loaded(grid, game);
    new
}

fn read(game: &VoxelGame, table: &[u32], [x, y, z]: [i32; 3]) -> Option<Box<[u32; CELLS]>> {
    let mut cells = Box::new([0; CELLS]);
    let loaded = game.each_cell(ChunkPos { x, y, z }, |i, block, light| {
        let kind = table.get(block.0 as usize).copied().unwrap_or(0);
        cells[i] = kind | cell(0, light >> 4, light & 15);
    });
    loaded.then_some(cells)
}

/// 每帧在区块网格上传之前调用：重建过网格的区块重读，卸载的清掉。
pub fn update(gpu: &mut Renderer, game: &VoxelGame, out: &FrameOutput) {
    STATE.with_borrow_mut(|slot| {
        let Some(mut grid) = gpu.grid_writer() else {
            *slot = None;
            return;
        };
        if slot.as_ref().is_some_and(|s| s.serial != grid.serial()) {
            *slot = None;
        }
        let state = slot.get_or_insert_with(|| start(&mut grid, game));
        for &key in &out.removed {
            state.drop_chunk(&mut grid, key);
        }
        state.recenter(&mut grid, game);
        for mesh in &out.meshes {
            state.queue(&mut grid, game, mesh.key);
        }
        let start = Instant::now();
        while let Some(key) = state.queue.pop() {
            if let Some(cells) = read(game, &state.table, key) {
                grid.set(key, &cells);
                state.resident.insert(key);
            } else {
                state.resident.remove(&key);
                grid.remove(key);
            }
            if start.elapsed() >= PER_FRAME {
                break;
            }
        }
    });
}

/// 还有区块等着送进网格。离屏截图要等它清空。
pub fn busy() -> bool {
    STATE.with_borrow(|state| state.as_ref().is_some_and(|s| !s.queue.is_empty()))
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

    #[test]
    fn leaves_let_reflections_through_and_torches_only_give_light() {
        let stone = BlockDef::solid("a:stone", 0);
        assert_eq!(kind(&stone), Some(0));
        let leaves = BlockDef {
            opaque: false,
            ..stone.clone()
        };
        assert_eq!(kind(&leaves), Some(LEAFY));
        let torch = BlockDef {
            emission: 14,
            opaque: false,
            shape: Shape::Boxes(Vec::new().into()),
            ..stone.clone()
        };
        assert_eq!(kind(&torch), Some(LAMP_ONLY));
        let glass = BlockDef {
            opaque: false,
            translucent: true,
            ..stone
        };
        assert_eq!(kind(&glass), None);
    }
}
