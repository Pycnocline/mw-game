//! 间接光实验的装配：算每种方块的颜色与发光，把加载和改动的区块送进体素网格。

use mw_graphics::grid::{cell, CELLS};
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_lab_radiance::{Feed, Radiance};
use mw_play::{FrameOutput, VoxelGame};
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::cell::RefCell;
use std::collections::{BTreeSet, VecDeque};

/// 每帧最多读这么多区块，避免刚打开时卡住。
const PER_FRAME: usize = 64;

struct State {
    feed: Feed,
    /// 按方块编号排列的格编码。
    table: Vec<u32>,
    pending: VecDeque<[i32; 3]>,
    queued: BTreeSet<[i32; 3]>,
}

impl State {
    fn queue(&mut self, key: [i32; 3]) {
        if self.queued.insert(key) {
            self.pending.push_back(key);
        }
    }
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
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

/// 整格不透明方块按顶面颜色进网格，发光方块按灯色进，其余当空气。
fn table(game: &VoxelGame) -> Vec<u32> {
    let blocks = game.tile_blocks();
    let (tiles, _) = crate::voxel_pack::tiles(&blocks, &game.tile_names());
    let registry = game.registry();
    let mut out = vec![0; registry.len()];
    for (name, faces) in &blocks {
        let Some(id) = registry.lookup(name) else {
            continue;
        };
        let Some(def) = registry.def(id) else {
            continue;
        };
        let value = if def.emission > 0 {
            cell(def.emission_color, def.emission)
        } else if def.opaque && def.visible {
            cell(average(&tiles, usize::from(faces[2])), 0)
        } else {
            0
        };
        out[id.0 as usize] = value;
    }
    out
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
        let mut new = State {
            feed,
            table: table(game),
            pending: VecDeque::new(),
            queued: BTreeSet::new(),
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
            state.queued.remove(&key);
            state.feed.remove(key);
        }
        for mesh in &out.meshes {
            state.queue(mesh.key);
        }
        let mut done = 0;
        while done < PER_FRAME {
            let Some(key) = state.pending.pop_front() else {
                break;
            };
            if !state.queued.remove(&key) {
                continue;
            }
            if let Some(cells) = read(game, &state.table, key) {
                state.feed.set(key, cells);
                done += 1;
            }
        }
    });
}
