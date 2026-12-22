//! 超远视距实验的装配：后台线程按世界生成规则算高度场，走远了就换一张。

use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_lab_horizon::{Feed, Field, Horizon, CELL, ID, REACH};
use mw_play::{FarTerrain, VoxelGame};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

/// 离上次中心超过这么远（方块）就重算。
const RECENTER: i32 = 384;

struct State {
    feed: Feed,
    ask: Sender<[i32; 2]>,
    ready: Receiver<Field>,
    center: [i32; 2],
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// 每种方块顶面贴图里不透明像素的平均色。
fn colors(game: &VoxelGame) -> HashMap<String, [u8; 4]> {
    let blocks = game.tile_blocks();
    let (tiles, _) = crate::voxel_pack::tiles(&blocks, &game.tile_names());
    blocks
        .iter()
        .map(|(name, faces)| (name.to_string(), average(&tiles, usize::from(faces[2]))))
        .collect()
}

fn average(tiles: &TileSet, layer: usize) -> [u8; 4] {
    let mut sum = [0u64; 3];
    let mut count = 0;
    let pixels = tiles
        .layers
        .get(layer)
        .into_iter()
        .flat_map(|l| l.chunks(4));
    for pixel in pixels.filter(|p| p[3] > 127) {
        count += 1;
        for (total, &v) in sum.iter_mut().zip(pixel) {
            *total += u64::from(v);
        }
    }
    let [r, g, b] = sum.map(|v| (v / count.max(1)) as u8);
    [r, g, b, 255]
}

/// 后台线程：收中心点，算好一张远景发回来。发送端丢掉后自己退出。
fn worker(
    terrain: FarTerrain,
    colors: Arc<HashMap<String, [u8; 4]>>,
) -> Result<(Sender<[i32; 2]>, Receiver<Field>), String> {
    let (ask, asked) = channel::<[i32; 2]>();
    let (done, ready) = channel();
    std::thread::Builder::new()
        .name("horizon".into())
        .spawn(move || {
            while let Ok(mut center) = asked.recv() {
                while let Ok(newer) = asked.try_recv() {
                    center = newer;
                }
                let field = Field::build(Field::origin_around(center), |x, z| {
                    let paint = |name: &str, shade: u16| {
                        let [r, g, b, a] =
                            colors.get(name).copied().unwrap_or([128, 128, 128, 255]);
                        let [r, g, b] = [r, g, b].map(|v| (u16::from(v) * shade / 100) as u8);
                        [r, g, b, a]
                    };
                    let half = i64::from(CELL) / 2;
                    let corner = (i64::from(x) - half, i64::from(z) - half);
                    match terrain.canopy(corner.0, corner.1, CELL.into()) {
                        // 树叶贴图镂空，远看比平均色暗一些。
                        Some((y, name)) => ((y + 1) as f32, paint(name, 92)),
                        None => {
                            let (y, name) = terrain.column(x.into(), z.into());
                            ((y + 1) as f32, paint(name, 100))
                        }
                    }
                });
                if done.send(field).is_err() {
                    break;
                }
            }
        })
        .map_err(|e| format!("远景线程起不来：{e}"))?;
    Ok((ask, ready))
}

fn here(game: &VoxelGame) -> [i32; 2] {
    let p = game.player().body.pos;
    [p.x.floor() as i32, p.z.floor() as i32]
}

/// 装上或撤掉远景。已经装着就只更新距离。世界给不出远处地表时什么也不画。
pub fn apply(on: bool, gpu: &mut Renderer, game: &VoxelGame) -> Result<(), String> {
    STATE.with_borrow_mut(|state| {
        let terrain = (on && state.is_none())
            .then(|| game.far_terrain())
            .flatten();
        if !on {
            gpu.remove_scene_effect(ID);
            *state = None;
        } else if let Some(terrain) = terrain {
            let (ask, ready) = worker(terrain, Arc::new(colors(game)))?;
            let feed = Feed::default();
            let own = feed.clone();
            gpu.set_scene_effect(ID, |device| Box::new(Horizon::new(device, own)))?;
            let center = here(game);
            let _ = ask.send(center);
            *state = Some(State {
                feed,
                ask,
                ready,
                center,
            });
        }
        Ok(())
    })
}

/// 开着远景时，雾要推到远处；返回 `None` 表示照原来的。
pub fn fog(radius_chunks: i32) -> Option<[f32; 2]> {
    STATE.with_borrow(|state| state.as_ref().map(|_| fog_range(radius_chunks)))
}

/// 每帧调用：走远了就重算，算好了交给渲染端。
pub fn frame(game: &VoxelGame) {
    STATE.with_borrow_mut(|state| {
        let Some(state) = state else {
            return;
        };
        let at = here(game);
        if (0..2).any(|i| (at[i] - state.center[i]).abs() > RECENTER) {
            state.center = at;
            let _ = state.ask.send(at);
        }
        let radius = game.view_distance();
        let mut inbox = state.feed.borrow_mut();
        // 留一圈重叠：边上的区块还没出网格时由远景顶上。
        inbox.near = ((radius - 1).max(1) * 16) as f32;
        inbox.fog = fog_range(radius);
        if let Ok(field) = state.ready.try_recv() {
            inbox.field = Some(field);
        }
    });
}

fn fog_range(radius_chunks: i32) -> [f32; 2] {
    [radius_chunks as f32 * 16. * 0.8, REACH * 0.95]
}

/// 离屏截图用：等到第一张远景算好。
pub fn wait(game: &VoxelGame) {
    STATE.with_borrow_mut(|state| {
        if let Some(state) = state {
            if let Ok(field) = state.ready.recv() {
                state.feed.borrow_mut().field = Some(field);
            }
        }
    });
    frame(game);
}
