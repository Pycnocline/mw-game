//! 单机炸药：点燃、连锁、挡墙、设备不坏、伤害、掉落和存档续炸，全部走真实宿主。

use mw_play::{PackConfig, VoxelGame, WorldProfile};
use mw_player::FrameInput;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, LocalPos, AIR};
use mw_worldgen::{FLAT_PRESET, FLAT_SURFACE};
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn config() -> StreamConfig {
    StreamConfig {
        radius_h: 3,
        radius_v: 2,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn open(dir: Option<PathBuf>) -> VoxelGame {
    let cfg = config();
    let (profile, packs) = (WorldProfile::stable(), PackConfig::default());
    let models = Models::default();
    let mut g =
        VoxelGame::open_with_preset(&models, dir, 5, cfg, profile, packs, FLAT_PRESET).unwrap();
    for _ in 0..1500 {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(Duration::from_millis(2));
        if g.stream_is_idle() {
            break;
        }
    }
    g
}

fn id(g: &VoxelGame, name: &str) -> BlockId {
    g.registry().lookup(name).expect(name)
}

/// 地面以下 `depth` 格、离出生点有一段距离的位置。
fn site(depth: i32) -> BlockPos {
    BlockPos::new(20, FLAT_SURFACE as i32 - depth, 20)
}

fn at(p: BlockPos, dx: i32, dy: i32, dz: i32) -> BlockPos {
    BlockPos::new(p.x + dx, p.y + dy, p.z + dz)
}

fn pos(p: BlockPos) -> [i32; 3] {
    [p.x, p.y, p.z]
}

/// 走到炸完为止，每帧 `dt` 秒。
fn burn(g: &mut VoxelGame, dt: f32) {
    for _ in 0..4000 {
        g.frame(&FrameInput::default(), dt);
        if !g.blast_active() {
            return;
        }
    }
    panic!("一直没炸完");
}

fn cells(
    x: RangeInclusive<i32>,
    y: RangeInclusive<i32>,
    z: RangeInclusive<i32>,
) -> impl Iterator<Item = (i32, i32, i32)> {
    x.flat_map(move |x| {
        let z = z.clone();
        y.clone()
            .flat_map(move |y| z.clone().map(move |z| (x, y, z)))
    })
}

fn holes(g: &VoxelGame, p: BlockPos) -> Vec<[i32; 3]> {
    let mut out = Vec::new();
    for y in -14..=14 {
        for z in -14..=14 {
            for x in -14..=14 {
                let q = at(p, x, y, z);
                if q.y < FLAT_SURFACE as i32 && g.block(q) == Some(AIR) {
                    out.push([x, y, z]);
                }
            }
        }
    }
    out
}

#[test]
fn a_lit_charge_digs_a_crater_and_the_same_one_at_any_frame_rate() {
    let mut seen = Vec::new();
    for dt in [0.004, 0.016, 0.07] {
        let mut g = open(None);
        let p = site(3);
        for dx in 0..3 {
            g.set_block(at(p, dx, 0, 0), id(&g, "base:tnt"));
        }
        // 旁边一片会塌的沙子，里面隔几格埋着接力的炸药：沙子落到哪会影响后面炸到哪。
        for (dx, dy, dz) in cells(-9..=9, -2..=2, -9..=-3) {
            let relay = dy == 0 && dx % 3 == 0 && dz % 3 == 0;
            let block = if relay { "base:tnt" } else { "base:sand" };
            g.set_block(at(p, dx, dy, dz), id(&g, block));
        }
        assert_eq!(g.ignite_charges(&[pos(p), pos(p), [0, 0, 0]], 500), 1);
        burn(&mut g, dt);
        // 给掉落的方块落稳的时间，再看坑。
        for _ in 0..(4.0 / dt) as usize {
            g.frame(&FrameInput::default(), dt);
        }
        seen.push(holes(&g, p));
    }
    assert!(seen[0].len() > 30, "炸出一个坑：{}", seen[0].len());
    assert!(seen[0] == seen[1] && seen[1] == seen[2], "坑与帧率无关");
}

#[test]
fn chests_machines_and_bedrock_stay_while_planks_go() {
    let mut g = open(None);
    let p = site(2);
    for (dx, name) in [(1, "base:planks"), (-1, "base:chest"), (0, "base:tnt")] {
        g.set_block(at(p, dx, 0, 0), id(&g, name));
    }
    g.set_block(at(p, 0, 0, 1), id(&g, "base:furnace"));
    g.set_block(at(p, 0, 0, -1), id(&g, "base:plank_slab"));
    g.ignite_charges(&[pos(p)], 100);
    burn(&mut g, 0.016);
    assert_eq!(g.block(at(p, 1, 0, 0)), Some(AIR), "木板炸掉");
    assert_eq!(g.block(at(p, 0, 0, -1)), Some(AIR), "台阶炸掉");
    assert_eq!(g.block(at(p, -1, 0, 0)), Some(id(&g, "base:chest")));
    assert_eq!(g.block(at(p, 0, 0, 1)), Some(id(&g, "base:furnace")));
}

#[test]
fn standing_next_to_a_blast_hurts_and_far_away_does_not() {
    let mut g = open(None);
    let feet = g.player().body.pos.floor().as_ivec3();
    let near = BlockPos::new(feet.x + 2, feet.y, feet.z);
    let full = g.vitals_view().health;
    g.set_block(at(near, 30, 0, 0), id(&g, "base:tnt"));
    g.ignite_charges(&[pos(at(near, 30, 0, 0))], 100);
    burn(&mut g, 0.016);
    assert_eq!(g.vitals_view().health, full, "离得远不受伤");
    g.set_block(near, id(&g, "base:tnt"));
    g.ignite_charges(&[pos(near)], 100);
    burn(&mut g, 0.016);
    g.frame(&FrameInput::default(), 0.016);
    assert!(g.vitals_view().health < full, "贴着炸会受伤");
}

#[test]
fn a_save_made_while_the_fuse_burns_blows_up_after_loading() {
    let dir: &Path = &std::env::temp_dir().join(format!("mw-blast-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(dir);
    let p = site(3);
    {
        let mut g = open(Some(dir.to_path_buf()));
        g.set_block(p, id(&g, "base:tnt"));
        g.ignite_charges(&[pos(p)], 5_000);
        g.frame(&FrameInput::default(), 0.016);
        g.save().unwrap();
        assert!(g.blast_active());
    }
    let mut g = open(Some(dir.to_path_buf()));
    burn(&mut g, 0.016);
    assert_eq!(g.block(p), Some(AIR));
    assert_eq!(g.block(at(p, 1, 0, 0)), Some(AIR), "续炸也炸出坑");
    let _ = std::fs::remove_dir_all(dir);
}

/// 炸到一半退出，再进来时世界还在载入：接着炸完，坑和没退出过的一样。
#[test]
fn quitting_mid_blast_and_coming_back_digs_the_same_crater() {
    let p = site(6);
    let lay = |g: &mut VoxelGame| {
        let charge = id(g, "base:tnt");
        let mut sites = Vec::new();
        for (dx, dy, dz) in cells(-3..=3, -3..=3, -3..=3) {
            g.set_block(at(p, dx, dy, dz), charge);
            sites.push(pos(at(p, dx, dy, dz)));
        }
        g.ignite_charges(&sites, 100);
    };
    let crater = |g: &mut VoxelGame| {
        burn(g, 0.016);
        for _ in 0..200 {
            g.frame(&FrameInput::default(), 0.016);
        }
        holes(g, p)
    };
    let mut whole = open(None);
    lay(&mut whole);
    let whole = crater(&mut whole);
    let dir: &Path = &std::env::temp_dir().join(format!("mw-blast-half-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(dir);
    {
        let mut g = open(Some(dir.to_path_buf()));
        lay(&mut g);
        while g.block(p) != Some(AIR) {
            g.frame(&FrameInput::default(), 0.016);
        }
        assert!(g.blast_active(), "还没炸完就存档");
        g.save().unwrap();
    }
    let mut g = VoxelGame::open_with_preset(
        &Models::default(),
        Some(dir.to_path_buf()),
        5,
        config(),
        WorldProfile::stable(),
        PackConfig::default(),
        FLAT_PRESET,
    )
    .unwrap();
    assert!(crater(&mut g) == whole);
    let _ = std::fs::remove_dir_all(dir);
}

/// 水池旁边炸坑：水面以下灌满，水面以上不进水，支撑没了的火把掉下来。
#[test]
fn a_crater_beside_deep_water_fills_up() {
    let mut g = open(None);
    let p = site(4);
    let water = id(&g, "base:water");
    let top = mw_worldgen::terrain::SEA_LEVEL as i32 - p.y;
    for (dx, dy, dz) in cells(-20..=-5, -6..=top, -8..=7) {
        g.set_block(at(p, dx, dy, dz), water);
    }
    let torch = at(p, 0, FLAT_SURFACE as i32 - p.y, 0);
    g.set_block(torch, id(&g, "base:torch_floor"));
    let charge = id(&g, "base:tnt");
    let mut sites = Vec::new();
    for (dx, dy, dz) in cells(-2..=2, -2..=2, -2..=2) {
        g.set_block(at(p, dx, dy, dz), charge);
        sites.push(pos(at(p, dx, dy, dz)));
    }
    g.ignite_charges(&sites, 100);
    burn(&mut g, 0.05);
    for _ in 0..200 {
        g.frame(&FrameInput::default(), 0.05);
    }
    let dry = holes(&g, p)
        .iter()
        .filter(|h| h[1] <= top && h[0] > -5)
        .count();
    assert_eq!(dry, 0, "水面以下没有干格子");
    assert_eq!(g.block(p), Some(water), "坑心灌满");
    assert_eq!(g.block(at(p, 0, top + 1, 0)), Some(AIR), "水面以上不进水");
    assert_ne!(
        g.block(torch),
        Some(id(&g, "base:torch_floor")),
        "悬空的火把掉下来"
    );
}

#[test]
fn a_detonation_is_reported_once_for_the_sound() {
    let mut g = open(None);
    let at = [8, FLAT_SURFACE as i32 + 1, 8];
    let charge = id(&g, "base:charge");
    g.set_block(BlockPos::new(at[0], at[1], at[2]), charge);
    assert_eq!(g.booms_after(0).1, []);
    assert_eq!(g.ignite_charges(&[at], 100), 1);
    for _ in 0..60 {
        g.frame(&FrameInput::default(), 0.05);
    }
    let (seen, booms) = g.booms_after(0);
    assert_eq!(booms.len(), 1);
    assert_eq!(booms[0].charges, 1);
    assert!((booms[0].at[0] - 8.5).abs() < 0.1);
    assert!(g.booms_after(seen).1.is_empty());
}

#[test]
fn a_remote_update_that_removes_lit_charges_counts_as_a_blast() {
    let mut g = open(None);
    let (lit, pos) = (id(&g, "base:charge_lit"), ChunkPos::new(0, 40, 0));
    let mut chunk = Chunk::filled(AIR);
    g.apply_remote_chunk(pos, chunk.clone());
    chunk.set(LocalPos { x: 1, y: 2, z: 3 }, lit);
    g.apply_remote_chunk(pos, chunk);
    assert!(g.booms_after(0).1.is_empty(), "摆上去不算炸");
    g.apply_remote_chunk(pos, Chunk::filled(AIR));
    let booms = g.booms_after(0).1;
    assert_eq!(booms.len(), 1);
    assert_eq!(booms[0].at, [1.5, 642.5, 3.5]);
}
