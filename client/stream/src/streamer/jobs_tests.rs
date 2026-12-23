//! 生成请求、游标和在途上限的测试。

use super::*;
use mw_world::{BlockDef, FaceCullMesher, Registry};
use std::sync::atomic::Ordering;

struct EmptySrc;
impl ChunkSource for EmptySrc {
    fn generate(&self, _pos: ChunkPos) -> Chunk {
        Chunk::default()
    }
}

fn test_streamer(threads: usize, rh: i32, rv: i32) -> ChunkStreamer {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let cfg = StreamConfig {
        threads,
        radius_h: rh,
        radius_v: rv,
        max_generating: 2,
        ..StreamConfig::default()
    };
    ChunkStreamer::new(
        Arc::new(EmptySrc),
        Arc::new(reg),
        Arc::new(FaceCullMesher),
        cfg,
    )
}

#[test]
fn cursor_resets_when_crossing_chunk_boundary_and_set_view() {
    let mut s = test_streamer(1, 3, 2);
    let _ = s.update(BlockPos::new(8, 8, 8));
    let advanced = s.load_cursor;
    assert!(advanced > 0);
    // 跨区块移动：游标必须归零（若生成槽位有空位则从头推进，已满则停在 0）。
    s.generating.clear();
    s.load_cursor = s.load_offsets.len();
    let _ = s.update(BlockPos::new(40, 8, 8));
    assert!(s.load_cursor > 0 && s.load_cursor <= s.cfg.max_generating * depth::MOST);
    s.load_cursor = s.load_offsets.len();
    let _ = s.update(BlockPos::new(72, 8, 8));
    assert!(s.load_cursor <= s.cfg.max_generating * depth::MOST);
    // set_view 改半径：刷新偏移表并重置游标。
    let old_len = s.load_offsets.len();
    s.load_cursor = s.load_offsets.len();
    s.set_view(5, 2);
    assert_eq!(s.view_radius(), 5);
    assert_eq!(s.load_cursor, 0);
    assert!(s.load_offsets.len() > old_len);
}

#[test]
fn max_meshing_caps_non_interactive_while_interactive_bypasses() {
    let mut s = test_streamer(1, 3, 2);
    s.center = ChunkPos::new(0, 0, 0);
    let max_m = s.max_meshing();
    assert_eq!(max_m, 4);
    // 放入 5×5×5 实心区块，保证 (0,0,0) 与 (1,0,0) 的 26 邻都齐全。
    for dy in -2..=2 {
        for dz in -2..=2 {
            for dx in -2..=2 {
                let cp = ChunkPos::new(dx, dy, dz);
                s.world
                    .insert_chunk(cp, Chunk::filled(mw_world::BlockId(1)));
            }
        }
    }
    // 非交互重建应严格受 max_meshing = 4 约束。
    let mut out = StreamUpdate::default();
    s.request_meshes(&mut out);
    assert!(s.meshing <= max_m, "meshing={} > max={max_m}", s.meshing);
    // 模拟已达上限：常规脏区块被挡住，显式 mark_interactive 的区块仍可旁路派发。
    s.meshing = max_m;
    let p_normal = BlockPos::new(4, 4, 4);
    let p_inter = BlockPos::new(16 + 4, 4, 4);
    s.world.set_block(p_normal, mw_world::BlockId(1));
    s.world.mark_mesh_dirty(p_normal.chunk());
    s.request_meshes(&mut out);
    assert_eq!(s.meshing, max_m);
    s.world.mark_mesh_dirty(p_inter.chunk());
    s.mark_interactive(p_inter);
    s.request_meshes(&mut out);
    assert_eq!(s.meshing, max_m + 1);
}

/// 只发请求、结果以后才到的来源，仿联机。
struct Remote(Arc<std::sync::atomic::AtomicUsize>);
impl ChunkSource for Remote {
    fn generate(&self, _pos: ChunkPos) -> Chunk {
        Chunk::default()
    }
    fn try_generate(&self, _pos: ChunkPos) -> Option<Chunk> {
        self.0.fetch_add(1, Ordering::Relaxed);
        None
    }
    fn deferred(&self) -> bool {
        true
    }
}

#[test]
fn a_remote_source_is_asked_for_a_full_batch_each_frame_but_no_more() {
    // 小机器一帧也要报得够多（只按生成上限报，铺世界会卡在帧率上）；核多的机器不能越报越多。
    for (base, most) in [(2, 32), (12, 192), (48, jobs::DEFERRED_MOST)] {
        let asked = Arc::default();
        let mut s = test_streamer(1, 8, 6);
        s.cfg.max_generating = base;
        s.source = Arc::new(Remote(Arc::clone(&asked)));
        s.update(BlockPos::new(8, 8, 8));
        assert_eq!(asked.load(Ordering::Relaxed), most, "基数 {base}");
        for _ in 0..20 {
            s.update(BlockPos::new(8, 8, 8));
            assert!(s.generating.len() <= most, "基数 {base}");
        }
    }
}
