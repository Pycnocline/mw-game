//! 只核对变过的箱子，与每刻逐个核对全部箱子的旧做法逐刻比对。

use mw_factory_host::{ChestSource, ChestSync, SourceSlot, WriteBack};
use mw_logistics::client::Shared;
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::Stack;
use mw_mod_logistics::site::{ChestAccess, Containers};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};
use std::collections::{BTreeMap, BTreeSet};

const FOREIGN: u32 = u32::MAX;
const PLACES: i32 = 12;

type Slots = Vec<Option<SourceSlot>>;

/// 记着变过坐标的服务端。物品 9 每格最多 16 件，偶数坐标是每格 200 件的抽屉柜。
#[derive(Default, Clone, PartialEq, Debug)]
struct Server {
    chests: BTreeMap<[i32; 3], Slots>,
    changed: BTreeSet<[i32; 3]>,
    writes: Vec<[i32; 3]>,
}

impl ChestSource for Server {
    fn slots(&self, pos: [i32; 3]) -> Option<Slots> {
        self.chests.get(&pos).cloned()
    }
    fn slot_cap(&self, pos: [i32; 3]) -> Option<u32> {
        (self.chests.contains_key(&pos) && pos[0] % 2 == 0).then_some(200)
    }
    fn write(
        &mut self,
        pos: [i32; 3],
        len: usize,
        changes: &[(usize, Option<(u32, u32)>)],
    ) -> Vec<(u32, u32)> {
        self.writes.push(pos);
        self.changed.insert(pos);
        let slots = self.chests.entry(pos).or_insert_with(|| vec![None; len]);
        let mut overflow = Vec::new();
        for &(i, new) in changes {
            slots[i] = new.map(|(item, count)| {
                let kept = count.min(if item == 9 { 16 } else { 200 });
                if count > kept {
                    overflow.push((item, count - kept));
                }
                SourceSlot::Plain(item, kept)
            });
        }
        overflow
    }
}

/// 改动前的同步，原样保留作参照。
#[derive(Default)]
struct Full(BTreeMap<BlockPos, Vec<Option<Stack>>>);

fn arr(p: BlockPos) -> [i32; 3] {
    [p.x, p.y, p.z]
}

impl Full {
    fn clear_removed(&mut self, cache: &Containers, source: &dyn ChestSource) {
        for (pos, handle) in cache.cached_chests() {
            if source.slots(arr(pos)).is_none() && self.0.remove(&pos).is_some() {
                let mut c = handle.write().unwrap();
                *c = Chest::new(c.slots().len(), c.stack_limit())
                    .with_unique_kind(c.is_unique_kind());
            }
        }
    }
    fn refresh(&mut self, cache: &Containers, source: &dyn ChestSource) {
        for (pos, handle) in cache.cached_chests() {
            let Some(slots) = source.slots(arr(pos)) else {
                continue;
            };
            let mut held = handle.write().unwrap();
            let cap = source.slot_cap(arr(pos));
            let mut chest = Chest::new(slots.len(), cap.unwrap_or(held.stack_limit()))
                .with_unique_kind(cap.is_some() || held.is_unique_kind());
            for (i, slot) in slots.iter().enumerate() {
                let stack = slot.map(|s| match s {
                    SourceSlot::Plain(item, count) => Stack { item, count },
                    SourceSlot::Foreign => Stack {
                        item: FOREIGN,
                        count: 1,
                    },
                });
                chest.set_slot(i, stack);
            }
            self.0.insert(pos, chest.slots().to_vec());
            *held = chest;
        }
    }
    fn write_back(&mut self, cache: &Containers, source: &mut dyn ChestSource) -> WriteBack {
        let mut out = WriteBack::default();
        for (pos, handle) in cache.cached_chests() {
            let now = handle.read().unwrap().slots().to_vec();
            let base = self.0.get(&pos);
            let mut changes = Vec::new();
            for (i, slot) in now.iter().enumerate() {
                let before = base.and_then(|b| b.get(i)).copied().flatten();
                if *slot != before && before.is_none_or(|s| s.item != FOREIGN) {
                    changes.push((i, slot.map(|s| (s.item, s.count))));
                }
            }
            if !changes.is_empty() {
                for (item, count) in source.write(arr(pos), now.len(), &changes) {
                    out.overflow.push((pos, item, count));
                }
                out.touched = true;
                self.0.insert(pos, now);
            }
        }
        out
    }
}

struct Side {
    world: World,
    cache: Containers,
    server: Server,
}

impl Side {
    fn new(reg: &Registry) -> Self {
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        Self {
            world,
            cache: Containers::new(reg, 64),
            server: Server::default(),
        }
    }
    fn contents(&self) -> Vec<(BlockPos, Chest)> {
        let all = self.cache.cached_chests().into_iter();
        all.map(|(p, c)| (p, c.read().unwrap().clone())).collect()
    }
    fn handle(&self, pos: BlockPos) -> Option<Shared<Chest>> {
        self.cache.cached_chest(pos).cloned()
    }
}

/// 一刻里的一次随机操作：种类、位置、两个随机数。
type Op = (u64, BlockPos, u64, u64);

/// 服务端一侧，两刻之间：放箱、拆箱、改一格、换成带附加数据的物品。
fn server_op(side: &mut Side, chest: mw_world::BlockId, (kind, pos, a, b): Op) {
    let at = arr(pos);
    let slot = match b % 5 {
        0 => None,
        1 => Some(SourceSlot::Foreign),
        n => Some(SourceSlot::Plain(3 * n as u32, 1 + (a % 16) as u32)),
    };
    match kind {
        0 => {
            side.world.set_block(pos, chest);
            side.server.chests.entry(at).or_insert(vec![None; 27]);
        }
        1 => {
            side.world.set_block(pos, AIR);
            side.server.chests.remove(&at);
        }
        // 只有一侧知道的箱子：另一侧晚一步，或根本没有。
        2 => drop(side.server.chests.remove(&at)),
        3 => drop(side.world.set_block(pos, chest)),
        4 => drop(side.world.set_block(pos, AIR)),
        _ => {
            let Some(slots) = side.server.chests.get_mut(&at) else {
                return;
            };
            slots[(a % 27) as usize] = slot;
        }
    }
    side.server.changed.insert(at);
}

/// 物品管一侧：接上箱子、放、取、直接改一格。
fn pipe_op(side: &mut Side, (kind, pos, a, b): Op) {
    if kind == 0 {
        side.cache.chest_endpoint(&side.world, pos);
        return;
    }
    let Some(handle) = side.handle(pos) else {
        return;
    };
    let mut chest = handle.write().unwrap();
    let stack = Stack {
        item: 3 * (b % 4) as u32,
        count: 1 + (a % 40) as u32,
    };
    match kind {
        1 | 2 => drop(chest.give(stack)),
        3 | 4 => drop(chest.take(stack.count, &|i| i != stack.item)),
        _ => drop(chest.set_slot((a % 27) as usize, (b % 3 > 0).then_some(stack))),
    }
}

#[test]
fn looking_only_at_changed_chests_matches_looking_at_all_of_them() {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    let chest = reg.lookup("base:chest").unwrap();
    let mut seen = [0; 3];
    for seed in 1..=80u64 {
        let mut rng = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut roll = move |n: u64| {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            (rng >> 20) % n
        };
        let (mut old, mut new) = (Side::new(&reg), Side::new(&reg));
        let (mut full, mut sync) = (Full::default(), ChestSync::default());
        for step in 0..200 {
            let mut ops = |kinds: u64, most: u64| -> Vec<Op> {
                (0..roll(most))
                    .map(|_| {
                        let pos = BlockPos::new(roll(PLACES as u64) as i32, 1, 1);
                        (roll(kinds), pos, roll(1 << 20), roll(1 << 20))
                    })
                    .collect()
            };
            // 两刻之间、处理方块事件时、推进中，三处都可能改。
            let (server, early, late) = (ops(10, 4), ops(6, 3), ops(6, 5));
            // 偶尔整份换过或宿主不报告变化，这一刻逐个核对。
            let known = roll(15) > 0;
            for side in [&mut old, &mut new] {
                server.iter().for_each(|&op| server_op(side, chest, op));
            }
            full.clear_removed(&old.cache, &old.server);
            old.server.changed.clear();
            let changed = std::mem::take(&mut new.server.changed);
            sync.note_source(known.then(|| changed.into_iter().collect()));
            sync.clear_removed(&new.cache, &new.server);
            assert_eq!(
                old.contents(),
                new.contents(),
                "种子 {seed} 第 {step} 刻清空后"
            );
            let mut drops = Vec::new();
            for side in [&mut old, &mut new] {
                let events = side.world.drain_events();
                let fell = side.cache.on_events(&side.world, &events);
                drops.push(
                    fell.into_iter()
                        .map(|d| (d.pos, d.items))
                        .collect::<Vec<_>>(),
                );
                early.iter().for_each(|&op| pipe_op(side, op));
            }
            assert_eq!(drops[0], drops[1], "种子 {seed} 第 {step} 刻拆箱掉落");
            full.refresh(&old.cache, &old.server);
            sync.refresh(&new.cache, &new.server);
            assert_eq!(
                old.contents(),
                new.contents(),
                "种子 {seed} 第 {step} 刻刷新后"
            );
            for side in [&mut old, &mut new] {
                late.iter().for_each(|&op| pipe_op(side, op));
            }
            let want = full.write_back(&old.cache, &mut old.server);
            let got = sync.write_back(&new.cache, &mut new.server);
            assert_eq!(want, got, "种子 {seed} 第 {step} 刻写回");
            assert_eq!(old.server.chests, new.server.chests);
            assert_eq!(old.server.writes, new.server.writes, "写回次序");
            assert_eq!(old.contents(), new.contents());
            seen[0] += usize::from(want.touched);
            seen[1] += usize::from(!want.overflow.is_empty());
            seen[2] += usize::from(!drops[0].is_empty());
        }
    }
    assert!(seen.iter().all(|&n| n > 50), "三种情况都要覆盖：{seen:?}");
}
