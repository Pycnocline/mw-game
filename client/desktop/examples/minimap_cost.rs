//! Cost of keeping the minimap picture current: whole redraw with one region lookup per read
//! (`old`), whole redraw today (`whole`), and `FollowMap` (`follow`).
//! cargo run --release --locked -p mw-desktop --example minimap_cost
#![deny(missing_docs, unsafe_code)]

use mw_map::{render, Column, FollowMap, Image, MapCache, Viewport};
use std::hint::black_box;
use std::time::{Duration, Instant};

const SIZE: (u32, u32) = (96, 96);

fn column(x: i32, z: i32, tick: i32) -> Column {
    let height = ((x as f32 * 0.1).sin() * 9.0 + (z as f32 * 0.07).cos() * 7.0) as i32;
    Column {
        height: height + tick,
        color: [(x & 255) as u8, (z & 255) as u8, 90],
        water: if height < -5 { 3 } else { 0 },
    }
}

/// The redraw before region cursors and `FollowMap`: two table lookups per pixel.
fn old_render(cache: &MapCache, view: &Viewport) -> Image {
    let mut rgba = Vec::with_capacity((view.size.0 * view.size.1 * 4) as usize);
    for py in 0..view.size.1 {
        for px in 0..view.size.0 {
            let (wx, wz) = view.to_world(px as f32 + 0.5, py as f32 + 0.5);
            let (x, z) = (wx.floor() as i32, wz.floor() as i32);
            let rgb = cache.get(x, z).map_or([20, 24, 30], |c| {
                let slope = cache
                    .get(x - 1, z - 1)
                    .map_or(0, |n| (c.height - n.height).clamp(-4, 4));
                let k = 1.0 + slope as f32 * 0.07;
                let lit = c.color.map(|v| (v as f32 * k).clamp(0.0, 255.0) as u8);
                if c.water == 0 {
                    return lit;
                }
                let t = 0.35 + 0.5 * (c.water.min(12) as f32 / 12.0);
                [(0, 20.0), (1, 48.0), (2, 120.0)]
                    .map(|(i, b): (usize, f32)| (lit[i] as f32 * (1.0 - t) + b * t) as u8)
            });
            rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
    }
    Image {
        width: view.size.0,
        height: view.size.1,
        rgba,
    }
}

fn main() {
    println!("| scene | way | P50 us | P99 us |\n|---|---|---|---|");
    for (scene, step, edits) in [
        ("cross one column", (1.0, 0.0), 0),
        ("cross a corner", (1.0, 1.0), 0),
        ("still, 1 column changes", (0.0, 0.0), 1),
        ("still, 1600 columns change", (0.0, 0.0), 1600),
        ("teleport", (97.0, 0.0), 0),
    ] {
        let mut cache = MapCache::default();
        for x in -300..500 {
            for z in -300..500 {
                cache.insert(x, z, column(x, z, 0));
            }
        }
        let mut map = FollowMap::new(SIZE);
        let mut at = (0.0f32, 0.0f32);
        map.follow(&cache, at);
        let mut times = [vec![], vec![], vec![]];
        for round in 1..=1000 {
            at.0 = (at.0 + step.0) % 400.0;
            at.1 = (at.1 + step.1) % 400.0;
            let changed: Vec<_> = (0..edits).map(|i| (i % 40 - 20, i / 40 - 20)).collect();
            for &(x, z) in &changed {
                cache.insert(x, z, column(x, z, round % 2));
            }
            let view = Viewport::new(at, 1.0, SIZE);
            let start = Instant::now();
            let old = old_render(&cache, &view);
            times[0].push(start.elapsed());
            let start = Instant::now();
            black_box(render(&cache, &view));
            times[1].push(start.elapsed());
            let start = Instant::now();
            map.patch(&cache, &changed);
            let new = map.follow(&cache, at);
            times[2].push(start.elapsed());
            assert_eq!(new, Some(&old), "{scene}: pictures differ");
        }
        for (way, mut t) in ["old", "whole", "follow"].into_iter().zip(times) {
            t.sort();
            let us = |d: Duration| d.as_secs_f64() * 1e6;
            println!(
                "| {scene} | {way} | {:.1} | {:.1} |",
                us(t[500]),
                us(t[990])
            );
        }
    }
    let mut cache = MapCache::default();
    for i in 0..1_000_000 {
        cache.insert(
            i % 1000 - 500,
            i / 1000 - 500,
            column(i % 1000, i / 1000, 0),
        );
    }
    let view = Viewport::new((3.0, 3.0), 1.0, (924, 460));
    let mut t = [vec![], vec![]];
    for _ in 0..40 {
        let start = Instant::now();
        let old = old_render(&cache, &view);
        t[0].push(start.elapsed());
        let start = Instant::now();
        let new = render(&cache, &view);
        t[1].push(start.elapsed());
        assert!(old == new);
    }
    for (way, mut t) in ["old", "whole"].into_iter().zip(t) {
        t.sort();
        println!(
            "| full-screen map 924x460 | {way} | {:.1} | {:.1} |",
            t[20].as_secs_f64() * 1e6,
            t[39].as_secs_f64() * 1e6
        );
    }
}
