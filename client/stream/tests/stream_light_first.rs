//! 区块第一次上屏就要有天光：光照还没轮到时先用估值，不画成一片黑。

mod common;
use common::{settle, streamer, Shown};
use mw_scene::voxel::{vertex::NORMALS, ChunkMesh};
use mw_world::{BlockPos, FloodLight, LightEngine, World};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// 朝上的面里最亮的天光。
fn top_sky(m: &ChunkMesh) -> u8 {
    let up = |n: u8| NORMALS[n as usize][1] > 0;
    let lit = m.opaque.vertices.iter().filter(|v| up(v.normal));
    lit.map(|v| v.sky_light).max().unwrap_or(0)
}

#[test]
fn chunks_are_never_shown_dark_and_settle_to_the_exact_light_while_moving() {
    let mut s = streamer(9, 3, 4, 3);
    let start = BlockPos::new(8, 72, 8);
    let mut first: HashMap<[i32; 3], u8> = HashMap::new();
    let mut last = HashMap::new();
    let begun = Instant::now();
    s.set_facing([1., 0.]);
    // 边加载边飞出加载半径之外，再等它算完。
    for step in 0..400 {
        let at = BlockPos::new(start.x + step / 3, start.y, start.z);
        let out = s.update(at);
        for m in &out.meshes {
            first.entry(m.key).or_insert_with(|| top_sky(m));
            last.insert(m.key, top_sky(m));
        }
        std::thread::sleep(Duration::from_millis(1));
        assert!(begun.elapsed() < Duration::from_secs(60));
    }
    let end = BlockPos::new(start.x + 133, start.y, start.z);
    let mut quiet = 0;
    while quiet < 3 {
        let out = s.update(end);
        quiet = if s.is_idle() { quiet + 1 } else { 0 };
        for m in &out.meshes {
            first.entry(m.key).or_insert_with(|| top_sky(m));
            last.insert(m.key, top_sky(m));
        }
        std::thread::sleep(Duration::from_millis(1));
        assert!(begun.elapsed() < Duration::from_secs(60), "{:?}", s.stats());
    }
    let bright: Vec<_> = last.iter().filter(|(_, &v)| v == 255).collect();
    assert!(bright.len() > 40, "露天区块太少，测试没有意义");
    for (key, _) in bright {
        assert!(
            first[key] >= 230,
            "{key:?} 首次上屏的天光只有 {}",
            first[key]
        );
    }

    let palette = common::registry();
    let mut reference = World::new();
    for p in s.world().loaded() {
        reference.insert_chunk(p, s.world().chunk(p).unwrap().clone());
    }
    FloodLight.update(&mut reference, &palette);
    for p in s.world().loaded() {
        assert!(
            s.world().light_chunk(p) == reference.light_chunk(p),
            "{p:?} 飞行后的光照与整体计算不一致"
        );
    }
    settle(&mut s, end, &mut Shown::default());
}
