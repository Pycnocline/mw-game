//! 服务端箱子同步每刻的耗时：逐个核对全部箱子，对比只看变过的箱子。
//!
//! 用法：`cargo run --release --locked -p mw-headless --example chest_sync_scale -- 1000,10000,100000`
use mw_factory_host::{ChestSource, ChestSync, SourceSlot};
use mw_logistics::Stack;
use mw_mod_logistics::site::{ChestAccess, Containers};
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

type Slots = Vec<Option<SourceSlot>>;

/// 内存里的服务端箱子。
#[derive(Default)]
struct Server(BTreeMap<[i32; 3], Slots>);

impl ChestSource for Server {
    fn slots(&self, pos: [i32; 3]) -> Option<Slots> {
        self.0.get(&pos).cloned()
    }
    fn write(
        &mut self,
        pos: [i32; 3],
        len: usize,
        changes: &[(usize, Option<(u32, u32)>)],
    ) -> Vec<(u32, u32)> {
        let slots = self.0.entry(pos).or_insert_with(|| vec![None; len]);
        for &(i, new) in changes {
            slots[i] = new.map(|(item, count)| SourceSlot::Plain(item, count));
        }
        Vec::new()
    }
}

/// `n` 个半满的 27 格箱子，每刻有 `busy`% 个被管线改一件。跑 60 刻，第一刻是全量核对，不计。
fn measure(n: i32, busy: usize, known: bool) -> Vec<Duration> {
    let mut reg = Registry::new();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    let block = reg.lookup("base:chest_t1").unwrap();
    let (mut world, mut server) = (World::new(), Server::default());
    let mut cache = Containers::new(&reg, 64);
    let mut handles = Vec::new();
    for i in 0..n {
        let at = BlockPos::new(i % 100, i / 10_000, i / 100 % 100);
        if world.chunk(at.chunk()).is_none() {
            world.insert_chunk(at.chunk(), Chunk::filled(AIR));
        }
        world.set_block(at, block);
        let slot = |k| (k % 2 == 0).then_some(SourceSlot::Plain(5, 10));
        let key = [at.x, at.y, at.z];
        server.0.insert(key, (0..27).map(slot).collect());
        handles.push((key, cache.chest_endpoint(&world, at).unwrap().1));
    }
    let (mut sync, mut changed, mut times) = (ChestSync::default(), None, Vec::new());
    for tick in 0..60 {
        let start = Instant::now();
        sync.note_source(changed.take().filter(|_| known));
        sync.clear_removed(&cache, &server);
        sync.refresh(&cache, &server);
        let before = start.elapsed();
        let touched = handles.iter().enumerate().filter(|(i, _)| i % 100 < busy);
        let moved = touched.map(|(_, (key, chest))| {
            let mut chest = chest.write().unwrap();
            if tick % 2 == 0 {
                chest.give(Stack { item: 5, count: 1 });
            } else {
                chest.take(1, &|_| true);
            }
            *key
        });
        changed = Some(moved.collect());
        let start = Instant::now();
        sync.write_back(&cache, &mut server);
        times.push(before + start.elapsed());
    }
    times.remove(0);
    times.sort_unstable();
    times
}

fn main() {
    let sizes = std::env::args().nth(1).unwrap_or("1000,10000".into());
    println!("箱子数 | 每刻变动 | 做法 | P50 微秒 | 最大 微秒");
    for n in sizes.split(',').map(|s| s.parse().expect("箱子数")) {
        for busy in [0, 1, 60, 100] {
            for (known, name) in [(false, "逐个核对"), (true, "只看变过的")] {
                let t = measure(n, busy, known);
                let us = |d: Duration| d.as_secs_f64() * 1e6;
                let (mid, max) = (us(t[t.len() / 2]), us(t[t.len() - 1]));
                println!("{n} | {busy}% | {name} | {mid:.1} | {max:.1}");
            }
        }
    }
}
