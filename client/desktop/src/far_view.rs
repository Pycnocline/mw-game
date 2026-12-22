//! 超远视距的装配：后台线程按世界生成规则算高度场，走远了就换一张。

use mw_graphics::voxel::pack::Tier;
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_horizon::{Bed, Cell as Spot, Feed, Field, Horizon, CELL, ID, REACH};
use mw_play::{FarTerrain, VoxelGame};
use std::cell::{Cell, RefCell};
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
    /// 要了一张还没收到。
    waiting: bool,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    static FORCED: Cell<bool> = const { Cell::new(false) };
    static FAILED: Cell<bool> = const { Cell::new(false) };
}

/// 每种方块顶面贴图里不透明像素的平均色。
fn colors(game: &VoxelGame) -> HashMap<String, [u8; 3]> {
    let blocks = game.tile_blocks();
    let (tiles, _) = crate::voxel_pack::tiles(&blocks, &game.tile_names());
    blocks
        .iter()
        .map(|(name, faces)| (name.to_string(), average(&tiles, usize::from(faces[2]))))
        .collect()
}

fn average(tiles: &TileSet, layer: usize) -> [u8; 3] {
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
    sum.map(|v| (v / count.max(1)) as u8)
}

/// 后台线程：收中心点，算好一张远景发回来。发送端丢掉后自己退出。
fn worker(
    terrain: FarTerrain,
    colors: Arc<HashMap<String, [u8; 3]>>,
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
                        let color = colors.get(name).copied().unwrap_or([128; 3]);
                        color.map(|v| (u16::from(v) * shade / 100) as u8)
                    };
                    let half = i64::from(CELL) / 2;
                    let corner = (i64::from(x) - half, i64::from(z) - half);
                    match terrain.canopy(corner.0, corner.1, CELL.into()) {
                        // 树叶贴图镂空，远看比平均色暗一些。
                        Some((y, name)) => Spot {
                            top: (y + 1) as f32,
                            color: paint(name, 92),
                            water: None,
                        },
                        None => {
                            let (y, name) = terrain.column(x.into(), z.into());
                            let water = name.ends_with("water").then(|| {
                                let (bed, name, tone) = terrain.under_water(x.into(), z.into());
                                Bed {
                                    depth: (y - bed).clamp(0, 255) as u8,
                                    color: paint(name, 100),
                                    tone,
                                }
                            });
                            // 水面比真的略低，和近处重叠的一圈由真水盖住。
                            let above = if water.is_some() { 0.7 } else { 1. };
                            Spot {
                                top: y as f32 + above,
                                color: paint(name, 100),
                                water,
                            }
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

/// 实验页打开时，最高档以外也画。
#[cfg(feature = "lab")]
pub fn force(on: bool) {
    FORCED.set(on);
}

/// 换世界时丢掉旧世界的远景。
pub fn reset(gpu: &mut Renderer) {
    gpu.remove_scene_effect(ID);
    STATE.set(None);
    FAILED.set(false);
}

/// 按当前档位装上或撤掉远景，并保持数据跟着玩家走。最高档总是装；
/// 世界给不出远处地表时什么也不画。
pub fn sync(gpu: &mut Renderer, game: &VoxelGame) {
    let top = gpu.voxels().is_some_and(|(v, _)| v.tier() == Tier::Top);
    let want = top || FORCED.get();
    let installed = STATE.with_borrow(Option::is_some);
    if want && !installed && !FAILED.get() {
        if let Some(terrain) = game.far_terrain() {
            if let Err(why) = install(gpu, game, terrain) {
                eprintln!("超远视距用不了：{why}");
                FAILED.set(true);
            }
            crate::voxel_view::fit_fog(gpu, game.view_distance());
        }
    } else if !want && installed {
        gpu.remove_scene_effect(ID);
        STATE.set(None);
        crate::voxel_view::fit_fog(gpu, game.view_distance());
    }
    frame(game);
}

fn install(gpu: &mut Renderer, game: &VoxelGame, terrain: FarTerrain) -> Result<(), String> {
    let (ask, ready) = worker(terrain, Arc::new(colors(game)))?;
    let feed = Feed::default();
    let own = feed.clone();
    gpu.set_scene_effect(ID, |device| Box::new(Horizon::new(device, own)))?;
    let center = here(game);
    let _ = ask.send(center);
    STATE.set(Some(State {
        feed,
        ask,
        ready,
        center,
        waiting: true,
    }));
    Ok(())
}

/// 开着远景时，雾要推到远处；返回 `None` 表示照原来的。
pub fn fog(radius_chunks: i32) -> Option<[f32; 2]> {
    STATE.with_borrow(|state| state.as_ref().map(|_| fog_range(radius_chunks)))
}

/// 走远了就重算，算好了交给渲染端。
fn frame(game: &VoxelGame) {
    STATE.with_borrow_mut(|state| {
        let Some(state) = state else {
            return;
        };
        let at = here(game);
        if (0..2).any(|i| (at[i] - state.center[i]).abs() > RECENTER) {
            state.center = at;
            state.waiting = state.ask.send(at).is_ok();
        }
        let radius = game.view_distance();
        let mut inbox = state.feed.borrow_mut();
        // 留一圈重叠：边上的区块还没出网格时由远景顶上。
        inbox.near = ((radius - 1).max(1) * 16) as f32;
        inbox.floor = Some(game.loaded_floor() as f32 + 16.);
        inbox.fog = fog_range(radius);
        // 近处水面比整格低 0.225。
        inbox.sea = (FarTerrain::SEA + 1) as f32 - 0.225;
        if let Ok(field) = state.ready.try_recv() {
            inbox.field = Some(field);
            state.waiting = false;
        }
    });
}

fn fog_range(radius_chunks: i32) -> [f32; 2] {
    [radius_chunks as f32 * 16. * 0.8, REACH * 0.95]
}

/// 离屏截图和测速用：按档位装好，并等远景算出来。
pub fn ready(gpu: &mut Renderer, game: &VoxelGame) {
    sync(gpu, game);
    wait(game);
}

/// 等到要的那张远景算好。
fn wait(game: &VoxelGame) {
    STATE.with_borrow_mut(|state| {
        if let Some(state) = state.as_mut().filter(|s| s.waiting) {
            if let Ok(field) = state.ready.recv() {
                state.feed.borrow_mut().field = Some(field);
                state.waiting = false;
            }
        }
    });
    frame(game);
}
