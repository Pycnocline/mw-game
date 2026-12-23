mod common;
use common::{registry, settle, streamer, Shown};
use mw_coord::Coord;
use mw_world::{BlockAccess, BlockId};
use mw_world::{BlockPos, ChunkMesher, FaceCullMesher, LightEngine, AIR};
use std::time::{Duration, Instant};

const START: BlockPos = BlockPos::new(8, 70, 8);

#[test]
fn settled_meshes_equal_direct_meshing_of_the_streamed_world() {
    let reg = registry();
    let mut s = streamer(7, 3, 2, 2);
    let mut shown = Shown::default();
    settle(&mut s, START, &mut shown);
    assert!(s.stats().loaded > 30);
    assert!(!shown.meshes.is_empty());
    for p in s.world().loaded().collect::<Vec<_>>() {
        let direct = FaceCullMesher.mesh(s.world(), &reg, p);
        let key = [p.x, p.y, p.z];
        match shown.meshes.get(&key) {
            Some(m) => {
                let same = |a: &mw_scene::voxel::MeshPart, b: &mw_world::MeshData| {
                    a.vertices.len() == b.vertices.len()
                        && a.indices.len() == b.indices.len()
                        && a.vertices.iter().zip(&b.vertices).all(|(x, y)| {
                            x.pos == y.pos
                                && x.sky_light == y.sky_light
                                && x.block_light == y.block_light
                                && x.ao == y.ao
                                && u32::from(x.tile) == y.texture
                        })
                };
                assert!(same(&m.opaque, &direct.opaque), "opaque {key:?}");
                assert!(
                    same(&m.translucent, &direct.translucent),
                    "translucent {key:?}"
                );
                assert!(m.opaque.is_valid() && m.translucent.is_valid());
            }
            None => assert!(
                direct.opaque.is_empty() && direct.translucent.is_empty(),
                "missing {key:?}"
            ),
        }
    }
}

#[test]
fn thread_count_does_not_change_the_result() {
    let run = |threads| {
        let mut s = streamer(-17, threads, 2, 2);
        let mut shown = Shown::default();
        settle(&mut s, START, &mut shown);
        shown.meshes
    };
    let (one, four) = (run(1), run(4));
    let mut keys: Vec<_> = one.keys().collect();
    keys.sort();
    assert_eq!(keys, {
        let mut k: Vec<_> = four.keys().collect();
        k.sort();
        k
    });
    let differing: Vec<_> = keys
        .into_iter()
        .filter(|k| {
            (&one[*k].opaque, &one[*k].translucent) != (&four[*k].opaque, &four[*k].translucent)
        })
        .collect();
    assert!(
        differing.is_empty(),
        "meshes differ at {:?}",
        &differing[..differing.len().min(5)]
    );
}

#[test]
fn edits_rebuild_the_chunk_and_its_border_neighbour() {
    let mut s = streamer(3, 2, 2, 2);
    let mut shown = Shown::default();
    settle(&mut s, START, &mut shown);
    // 在区块 x 边界上挖掉一个地表以下的实心块。
    let surface = (0..16)
        .map(|y| BlockPos::new(15, 48 + y, 8))
        .find(|p| s.world().block_or_air(*p) != AIR)
        .expect("solid block");
    let (a, b) = (
        surface.chunk(),
        BlockPos::new(surface.x + 1, surface.y, surface.z).chunk(),
    );
    assert_ne!(a, b);
    let before: Vec<_> = [a, b]
        .iter()
        .map(|c| shown.meshes.get(&[c.x, c.y, c.z]).map_or(0, |m| m.revision))
        .collect();
    s.world_mut().set_block(surface, AIR);
    settle(&mut s, START, &mut shown);
    for (c, old) in [a, b].iter().zip(before) {
        let m = shown.meshes.get(&[c.x, c.y, c.z]).expect("rebuilt");
        assert!(m.revision > old, "{c:?} was not rebuilt");
    }
}

#[test]
fn walking_away_unloads_and_streams_new_ground() {
    let mut s = streamer(11, 3, 2, 1);
    let mut shown = Shown::default();
    settle(&mut s, START, &mut shown);
    let first: Vec<_> = shown.meshes.keys().copied().collect();
    let far = BlockPos::new(START.x + 16 * 40, START.y, START.z);
    settle(&mut s, far, &mut shown);
    assert!(
        first.iter().all(|k| !shown.meshes.contains_key(k)),
        "old meshes must be released"
    );
    assert!(shown
        .meshes
        .keys()
        .all(|k| (k[0] - far.x.div_euclid(16)).abs() <= 3));
    assert!(!shown.meshes.is_empty());
    assert!(s.stats().loaded < 200);
}

#[test]
fn chunks_are_rebuilt_rarely_during_initial_load() {
    let mut s = streamer(5, 4, 3, 2);
    let mut shown = Shown::default();
    settle(&mut s, START, &mut shown);
    let total: u32 = shown.builds.values().sum();
    let ratio = f64::from(total) / shown.builds.len() as f64;
    eprintln!("builds per chunk: {ratio:.2}");
    assert!(ratio < 2.5, "too many rebuilds: {ratio}");
}

#[test]
fn threaded_light_equals_synchronous_relight_of_the_same_chunks() {
    let reg = registry();
    for threads in [1, 2, 4] {
        let mut s = streamer(9, threads, 2, 2);
        let mut shown = Shown::default();
        settle(&mut s, START, &mut shown);
        // 参考：把同样的区块放进新世界，用同步光照引擎算到稳定。
        let mut reference = mw_world::World::new();
        let mut order: Vec<_> = s.world().loaded().collect();
        order.sort();
        for p in &order {
            reference.insert_chunk(*p, s.world().chunk(*p).unwrap().clone());
        }
        mw_world::FloodLight.update(&mut reference, &reg);
        for p in order {
            assert_eq!(
                s.world().light_chunk(p),
                reference.light_chunk(p),
                "light differs at {p:?} (threads={threads})"
            );
        }
    }
}

#[test]
fn edited_chunks_are_handed_back_when_unloaded_and_on_request() {
    let mut s = streamer(11, 3, 2, 1);
    let mut shown = Shown::default();
    settle(&mut s, START, &mut shown);
    assert!(s.take_modified().is_empty(), "loading alone is not an edit");
    let spot = BlockPos::new(START.x, START.y - 6, START.z);
    let other = BlockPos::new(START.x + 16, START.y - 6, START.z);
    for p in [spot, other] {
        let now = s.world().block(p).unwrap();
        let new = if now == BlockId(1) {
            BlockId(3)
        } else {
            BlockId(1)
        };
        assert!(s.world_mut().set_block(p, new).is_some());
    }
    // 定时存档：取走副本，区块仍在世界里。
    let saved = s.take_modified();
    assert_eq!(saved.len(), 2);
    assert!(s.world().is_loaded(spot.chunk()));
    // 再改一次，然后走远：被卸载的改动区块必须交还，内容含最新改动。
    s.world_mut().set_block(spot, BlockId(2));
    assert!(s.world().is_modified(spot.chunk()));
    let far = BlockPos::new(START.x + 16 * 40, START.y, START.z);
    settle(&mut s, far, &mut shown);
    let back: Vec<_> = shown
        .evicted
        .iter()
        .filter(|(p, _)| *p == spot.chunk())
        .collect();
    assert_eq!(back.len(), 1);
    assert_eq!(back[0].1.get(spot.local()), BlockId(2));
    assert!(shown.evicted.len() <= 2, "未改动的区块不应交还");
}

#[test]
fn empty_chunk_short_circuit_removes_live_mesh() {
    let mut s = streamer(7, 2, 2, 2);
    let mut shown = Shown::default();
    settle(&mut s, START, &mut shown);
    let air_cp = s
        .world()
        .loaded()
        .find(|&p| s.world().chunk(p).is_some_and(mw_world::Chunk::is_empty))
        .expect("at least one empty loaded chunk");
    let pos = air_cp.origin().offset([4, 4, 4]);
    let key = [air_cp.x, air_cp.y, air_cp.z];
    assert!(!shown.meshes.contains_key(&key));
    s.world_mut().set_block(pos, BlockId(1));
    settle(&mut s, START, &mut shown);
    assert!(shown.meshes.contains_key(&key));
    s.world_mut().set_block(pos, AIR);
    settle(&mut s, START, &mut shown);
    assert!(!shown.meshes.contains_key(&key));
}

#[test]
fn a_mesh_finished_in_the_frame_its_chunk_unloads_is_not_shown() {
    let mut s = streamer(5, 3, 3, 2);
    let mut at = BlockPos::new(8, 72, 8);
    for round in 0..12 {
        // 等到有网格做完、还没收，再一步走出加载范围。
        let start = Instant::now();
        while s.stats().meshing == 0 {
            s.update(at);
            assert!(start.elapsed() < Duration::from_secs(60), "{round}");
        }
        std::thread::sleep(Duration::from_millis(40));
        at = BlockPos::new(at.x + 16 * 20, at.y, at.z);
        let out = s.update(at);
        for m in &out.meshes {
            let key = m
                .key
                .map(|v| Coord::try_from(v).expect("区块键超出坐标范围"));
            assert!(!out.removed.contains(&key), "{:?} 又撤又上屏", m.key);
        }
    }
}
