//! Per-frame cost of keeping the map fresh, before (`old`, whole square in turn) and after
//! (`new`, marked columns only), and the main-thread cost of one autosave.
//! cargo run --release --locked -p mw-desktop --example map_refresh
#![deny(missing_docs, unsafe_code)]

use mw_map::{color_of, Column, MapCache, Sweep};
use mw_map_world::{mark_event, mark_height, WorldColumns};
use mw_world::{
    BlockAccess, BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR,
};
use std::collections::HashMap;
use std::time::{Duration, Instant};

const RADIUS: i32 = 80;
const BUDGET: usize = 1600;

/// The refresh as it was before dirty columns: one map entry per column, square re-read in turn.
#[derive(Default)]
struct FullScan {
    cols: HashMap<(i32, i32), Column>,
    cursor: usize,
}

impl FullScan {
    fn scan(
        &mut self,
        world: &World,
        reg: &dyn BlockRegistry,
        center: (i32, i32),
        near_y: i32,
        radius: i32,
        budget: usize,
    ) {
        let side = (radius * 2 + 1) as usize;
        let total = side * side;
        for _ in 0..budget.min(total) {
            let i = self.cursor % total;
            self.cursor = (self.cursor + 1) % total;
            let x = center.0 - radius + (i % side) as i32;
            let z = center.1 - radius + (i / side) as i32;
            if let Some(col) = column(world, reg, x, z, near_y) {
                self.cols.insert((x, z), col);
            }
        }
    }

    /// The old single save file: 16 bytes per column, all of them, every save.
    fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.cols.len() * 16);
        for (&(x, z), c) in &self.cols {
            for v in [x, z, c.height] {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.extend_from_slice(&c.color);
            out.push(c.water);
        }
        out
    }
}

fn column(world: &World, reg: &dyn BlockRegistry, x: i32, z: i32, near_y: i32) -> Option<Column> {
    let mut y = near_y + 80;
    let floor = near_y - 160;
    while y >= floor {
        let Some(b) = world.block(BlockPos::new(x, y, z)) else {
            y = y.div_euclid(16) * 16 - 1;
            continue;
        };
        let def = match if b == AIR { None } else { reg.def(b) } {
            Some(d) if d.solid || d.liquid => d,
            _ => {
                y -= 1;
                continue;
            }
        };
        if !def.liquid {
            return Some(Column {
                height: y,
                color: color_of(&def.name),
                water: 0,
            });
        }
        let (mut depth, mut bed, mut yy) = (0u8, (y, color_of(&def.name)), y);
        while depth < 40 {
            yy -= 1;
            match world
                .block(BlockPos::new(x, yy, z))
                .and_then(|b| reg.def(b))
            {
                Some(d) if d.liquid => depth += 1,
                Some(d) => {
                    bed = (yy, color_of(&d.name));
                    break;
                }
                None => break,
            }
        }
        return Some(Column {
            height: bed.0,
            color: bed.1,
            water: depth.saturating_add(1),
        });
    }
    None
}

/// A loaded world seen through [`mw_map_world::BlockSource`], as the hosts do.
struct Loaded<'a>(pub &'a World, pub &'a mw_world::Registry);

impl mw_map_world::BlockSource for Loaded<'_> {
    fn block(&self, p: BlockPos) -> Option<mw_world::BlockId> {
        self.0.block(p)
    }
    fn registry(&self) -> &dyn BlockRegistry {
        self.1
    }
    fn is_air(&self, chunk: mw_world::ChunkPos) -> bool {
        self.0
            .chunk(chunk)
            .is_some_and(|c| c.uniform() == Some(AIR))
    }
}

fn ground(x: i32, z: i32) -> i32 {
    let (x, z) = (x as f32 / 23.0, z as f32 / 31.0);
    64 + ((x.sin() + z.cos()) * 9.0) as i32
}

fn report(name: &str, mut times: Vec<Duration>) {
    times.sort();
    let us = |q: f64| times[((times.len() - 1) as f64 * q) as usize].as_secs_f64() * 1e6;
    println!(
        "{name}: P50={:.1} P99={:.1} max={:.1} us",
        us(0.5),
        us(0.99),
        us(1.0)
    );
}

/// Load or unload one column of chunks, eight high, as the streamer would.
fn stream(world: &mut World, reg: &Registry, cx: i32, cz: i32, load: bool) {
    let stone = reg.lookup("base:stone").unwrap();
    for cy in 0..8 {
        let pos = ChunkPos::new(cx, cy, cz);
        if !load {
            world.remove_chunk(pos);
            continue;
        }
        let mut chunk = Chunk::filled(AIR);
        let o = pos.origin();
        for i in 0..16 * 16 * 16 {
            let p = o.offset([i & 15, i >> 8, (i >> 4) & 15]);
            if p.y <= ground(p.x, p.z) {
                chunk.set(p.local(), stone);
            }
        }
        world.insert_chunk(pos, chunk);
    }
}

fn main() {
    let mut reg = Registry::new();
    let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    for scene in ["still", "walk", "fly", "edit"] {
        let mut world = World::new();
        let near = -7..=7;
        for cx in near.clone() {
            for cz in near.clone() {
                stream(&mut world, &reg, cx, cz, true);
            }
        }
        world.drain_events();
        let (mut old, mut new) = (FullScan::default(), MapCache::default());
        let mut sweep = Sweep::new(RADIUS);
        let mut times = [vec![], vec![]];
        let (mut x, mut loaded) = (0.0f32, 7);
        for frame in 0..660 {
            // Blocks per frame at 60 fps: 4.3 blocks/s on foot, 22 blocks/s flying.
            x += match scene {
                "walk" => 0.072,
                "fly" => 0.36,
                _ => 0.0,
            };
            let at = (x as i32, 0);
            while loaded < at.0.div_euclid(16) + 7 {
                loaded += 1;
                for cz in near.clone() {
                    stream(&mut world, &reg, loaded, cz, true);
                    stream(&mut world, &reg, loaded - 15, cz, false);
                }
            }
            if scene == "edit" {
                // A busy base: 64 surface blocks change every frame.
                for i in 0..64 {
                    let (bx, bz) = (i % 16 * 5 - 40, i / 16 * 5);
                    let p = BlockPos::new(bx, ground(bx, bz) + 1, bz);
                    world.set_block(p, if frame % 2 == 0 { stone } else { AIR });
                }
            }
            let y = ground(at.0, 0) + 1;
            let events = world.drain_events();
            let src = Loaded(&world, &reg);
            let start = Instant::now();
            old.scan(&world, &reg, at, y, RADIUS, BUDGET);
            let mid = Instant::now();
            let old_y = sweep.near_y();
            sweep.aim(at, y);
            mark_height(&mut sweep, &src, old_y);
            events.iter().for_each(|e| mark_event(&mut sweep, e));
            new.refresh(&mut sweep, &WorldColumns(&src), BUDGET);
            // The first second fills the empty map.
            if frame >= 60 {
                times[0].push(mid - start);
                times[1].push(mid.elapsed());
            }
        }
        let [a, b] = times;
        report(&format!("{scene} old"), a);
        report(&format!("{scene} new"), b);
    }
    save_cost();
}

/// One autosave after a short walk on a map with `n` explored columns.
fn save_cost() {
    let dir = std::env::temp_dir().join(format!("map-refresh-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for n in [10_000, 100_000, 1_000_000] {
        let side = (n as f64).sqrt() as i32;
        let (mut old, mut new) = (FullScan::default(), MapCache::default());
        for i in 0..n {
            let (x, z) = (i % side, i / side);
            let c = Column {
                height: ground(x, z),
                color: [1, 2, 3],
                water: 0,
            };
            old.cols.insert((x, z), c);
            new.insert(x, z, c);
        }
        new.take_changed();
        let (mut a, mut b) = (vec![], vec![]);
        for round in 0..15 {
            for i in 0..1000 {
                let c = Column {
                    height: round,
                    color: [0; 3],
                    water: 0,
                };
                old.cols.insert((i % 40, i / 40), c);
                new.insert(i % 40, i / 40, c);
            }
            let start = Instant::now();
            std::fs::write(dir.join("map.bin"), old.to_bytes()).unwrap();
            a.push(start.elapsed());
            let start = Instant::now();
            // The main thread only hands the regions over; bytes and files are the writer's.
            std::hint::black_box(new.take_changed());
            b.push(start.elapsed());
        }
        report(&format!("save {n} old"), a);
        report(&format!("save {n} new, main thread"), b);
    }
    std::fs::remove_dir_all(dir).unwrap();
}
