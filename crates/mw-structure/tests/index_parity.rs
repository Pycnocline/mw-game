//! 空间索引与改动前的全表扫描逐步对照：同一串编辑、区块流入流出下，事件序列与成型状态完全一致。
mod reference;

use mw_structure::{Blueprint, Check, StructureEvent, Structures};
use mw_world::{
    BlockAccess, BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World,
    WorldEvent, AIR,
};
use std::collections::BTreeMap;

const NAMES: [&str; 6] = ["a_ctl", "b_ctl", "c_ctl", "shell", "port", "cap"];

/// 三份蓝图：带可空格的小盒子、伸缩炉、伸到两个区块以外的长臂。
const BLUEPRINTS: [&str; 3] = [
    r#"{"id":"box","controllers":["base:a_ctl"],"cells":[
      {"at":[-1,0,0],"blocks":["base:shell"]},{"at":[1,0,0],"blocks":["base:shell","base:cap"]},
      {"at":[0,1,0],"blocks":["base:port"],"port":"item_in"},
      {"at":[0,2,0],"blocks":["base:shell"],"optional":true},
      {"at":[0,0,1],"blocks":["base:port"],"port":"power","optional":true}]}"#,
    r#"{"id":"furnace","controllers":["base:b_ctl"],"cells":[{"at":[0,-1,0],"blocks":["base:shell"]}],
      "telescope":{"step":[0,0,1],"min":1,"max":4,"cells":[{"at":[0,0,1],"blocks":["base:shell"]}],
      "tail":[{"at":[0,0,1],"blocks":["base:cap"]}]}}"#,
    r#"{"id":"arm","controllers":["base:c_ctl","base:a_ctl"],"cells":[
      {"at":[19,0,0],"blocks":["base:cap"]},{"at":[0,0,-1],"blocks":["base:shell"]}]}"#,
];

/// 固定种子的线性同余序列，不引入外部随机库。
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) % n as u64) as usize
    }
}

struct Rig {
    world: World,
    ids: Vec<BlockId>,
    blueprints: Vec<Blueprint>,
    /// 流出的区块，流入时原样或改过再放回。
    away: BTreeMap<ChunkPos, Chunk>,
    new: Structures,
    old: reference::Structures,
    rng: Rng,
}

impl Rig {
    /// `large`：改按格跟踪的门槛，`Some(0)` 让能按格的蓝图都走那条路。
    fn open(seed: u64, large: Option<usize>) -> Self {
        let mut reg = Registry::new();
        for (i, n) in NAMES.iter().enumerate() {
            reg.register(BlockDef::solid(&format!("base:{n}"), i as u32 + 1))
                .unwrap();
        }
        let blueprints: Vec<_> = BLUEPRINTS
            .iter()
            .map(|b| Blueprint::from_json(b, &reg).unwrap())
            .collect();
        let (mut new, mut old) = (Structures::default(), reference::Structures::default());
        if let Some(cells) = large {
            new.set_incremental_threshold(cells);
        }
        for bp in &blueprints {
            assert_eq!(new.add_blueprint(bp.clone()), old.add_blueprint(bp.clone()));
        }
        let mut world = World::new();
        for (x, y, z) in chunks() {
            world.insert_chunk(ChunkPos::new(x, y, z), Chunk::filled(AIR));
        }
        world.drain_events();
        Self {
            world,
            ids: NAMES
                .iter()
                .map(|n| reg.lookup(&format!("base:{n}")).unwrap())
                .collect(),
            blueprints,
            away: BTreeMap::new(),
            new,
            old,
            rng: Rng(seed),
        }
    }

    fn any_pos(&mut self) -> BlockPos {
        // 挤在区块交界附近，让结构互相重叠又跨区块。
        BlockPos::new(
            self.rng.below(28) as i32 - 14,
            self.rng.below(10) as i32 - 5,
            self.rng.below(12) as i32 - 6,
        )
    }

    /// 一次编辑：照蓝图搭整座结构，或在随机处放、拆一块。
    fn edit(&mut self) {
        let at = self.any_pos();
        if self.rng.below(4) == 0 {
            let bp = self.blueprints[self.rng.below(3)].clone();
            self.world.set_block(at, bp.controllers[0]);
            let tail = bp.telescope.iter().flat_map(|t| {
                let end = std::array::from_fn(|i| t.tail[0].at[i] + t.step[i]);
                [(t.cells[0].at, &t.cells[0].slot), (end, &t.tail[0].slot)]
            });
            for (d, slot) in bp.cells.iter().map(|c| (c.at, &c.slot)).chain(tail) {
                let (mw_structure::Slot::Shell { allowed, .. }
                | mw_structure::Slot::Port { allowed, .. }) = slot;
                self.world.set_block(at.offset(d), allowed[0]);
            }
        } else {
            let pick = self.rng.below(self.ids.len() * 2);
            let id = self.ids.get(pick).copied().unwrap_or(AIR);
            self.world.set_block(at, id);
        }
    }

    /// 流出一个区块。
    fn unload(&mut self) {
        let (x, y, z) = chunks().nth(self.rng.below(24)).unwrap();
        let pos = ChunkPos::new(x, y, z);
        if let Some(chunk) = self.world.remove_chunk(pos) {
            self.away.insert(pos, chunk);
        }
    }

    /// 流入一个已流出的区块，三次里有一次内容在外面被改过。
    fn load(&mut self) {
        if self.away.is_empty() {
            return;
        }
        let nth = self.rng.below(self.away.len());
        let pos = *self.away.keys().nth(nth).unwrap();
        let mut chunk = self.away.remove(&pos).unwrap();
        if self.rng.below(4) == 0 {
            chunk = Chunk::filled(AIR);
        }
        if self.rng.below(3) == 0 {
            let to = self.ids[self.rng.below(self.ids.len())];
            let from = self.ids[self.rng.below(self.ids.len())];
            chunk.remap_blocks(|b| if b == from { to } else { b });
        }
        self.world.insert_chunk(pos, chunk);
    }

    /// 把这一批事件交给两边，事件序列与全部状态都要相同。
    fn deliver(&mut self) {
        let (new, old) = self.feed();
        assert_eq!(new, old);
        self.assert_same();
    }

    /// 混合批次：参考实现按改动前的顺序，先处理编辑再重报。
    fn feed_mixed(&mut self, filtered: bool) {
        let events = self.world.drain_events();
        let mut loaded = Vec::new();
        for e in &events {
            match *e {
                // 单机宿主滤掉纯地形区块的流入：原实现看不到，新实现只记下。
                WorldEvent::ChunkLoaded(c)
                    if filtered && self.world.chunk(c).is_some_and(Chunk::is_empty) =>
                {
                    self.new.defer_chunk(c)
                }
                WorldEvent::ChunkLoaded(c) => loaded.push(c),
                WorldEvent::ChunkUnloaded(c) => self.new.defer_chunk(c),
                WorldEvent::BlockChanged { .. } => {}
            }
        }
        self.new.on_chunks_loaded(&self.world, &loaded);
        self.new.on_events(&self.world, &events);
        for &c in &loaded {
            self.old.scan_chunk(&self.world, c);
        }
        self.old.on_events(&self.world, &events);
        self.old.load_chunks(&self.world, &loaded);
    }

    /// 把这一批事件交给两边，返回各自的事件序列。
    fn feed(&mut self) -> (Vec<StructureEvent>, Vec<StructureEvent>) {
        let events = self.world.drain_events();
        let mut loaded = Vec::new();
        for e in &events {
            match *e {
                WorldEvent::ChunkLoaded(c) => loaded.push(c),
                WorldEvent::ChunkUnloaded(c) => self.new.defer_chunk(c),
                WorldEvent::BlockChanged { .. } => {}
            }
        }
        let mut new = self.new.on_chunks_loaded(&self.world, &loaded);
        let mut old = self.old.load_chunks(&self.world, &loaded);
        new.extend(self.new.on_events(&self.world, &events));
        old.extend(self.old.on_events(&self.world, &events));
        (new, old)
    }

    fn assert_same(&self) {
        assert!(self.new.controllers().eq(self.old.controllers()));
        let mut formed = 0;
        for c in self.new.controllers() {
            assert_eq!(self.new.state(c), self.old.state(c), "{c:?}");
            formed += usize::from(matches!(self.new.state(c), Some(Check::Formed(_))));
        }
        assert_eq!(self.new.formed_count(), formed);
        assert_eq!(self.new.tracked_count(), self.new.controllers().count());
    }
}

/// 世界的区块范围，4 × 2 × 3 = 24 块。
fn chunks() -> impl Iterator<Item = (i32, i32, i32)> {
    (-2..2).flat_map(|x| (-1..1).flat_map(move |y| (-2..1).map(move |z| (x, y, z))))
}

#[test]
fn random_edits_send_the_same_events_as_the_full_scan() {
    let mut formed = 0;
    for (seed, large) in (0..24).flat_map(|s| [(s, None), (s, Some(0))]) {
        let mut r = Rig::open(seed, large);
        for _ in 0..80 {
            for _ in 0..=r.rng.below(6) {
                r.edit();
            }
            r.deliver();
            formed += r.new.formed_count();
        }
    }
    assert!(
        formed > 200,
        "随机序列要真的搭出结构，否则对照没有意义：{formed}"
    );
}

#[test]
fn random_chunk_loads_send_the_same_events_as_the_full_scan() {
    for (seed, large) in (100..124).flat_map(|s| [(s, None), (s, Some(0))]) {
        let mut r = Rig::open(seed, large);
        // 先搭好再全部流出，然后逐批流入，期间穿插编辑。
        for _ in 0..70 {
            r.edit();
        }
        for (x, y, z) in chunks() {
            let pos = ChunkPos::new(x, y, z);
            r.away.insert(pos, r.world.remove_chunk(pos).unwrap());
        }
        r.world.drain_events();
        while !r.away.is_empty() {
            for _ in 0..=r.rng.below(4) {
                r.load();
            }
            r.deliver();
            r.edit();
            r.deliver();
        }
    }
}

/// 流出、流入与编辑混在一起。控制器自己的区块在场时，两边每一步结果都相同，与批次怎么混无关。
/// 允许的差异只有一种：控制器自己不在场时，新实现保持上次结果，改动前则看旁边碰巧有没有别的控制器在场。
#[test]
fn chunks_coming_and_going_leave_every_loaded_structure_the_same() {
    let (mut compared, mut formed, mut kept) = (0, 0, 0);
    for (seed, large) in (200..328).flat_map(|s| [(s, None), (s, Some(0))]) {
        let mut r = Rig::open(seed, large);
        for _ in 0..100 {
            for _ in 0..r.rng.below(4) {
                match r.rng.below(4) {
                    0 => r.unload(),
                    1 => r.load(),
                    // 不经流出，在场的区块直接换成空的。
                    2 if r.rng.below(6) == 0 => {
                        let (x, y, z) = chunks().nth(r.rng.below(24)).unwrap();
                        let pos = ChunkPos::new(x, y, z);
                        r.away.remove(&pos);
                        r.world.insert_chunk(pos, Chunk::filled(AIR));
                    }
                    _ => r.edit(),
                }
            }
            r.feed_mixed(seed % 2 == 0);
            assert!(r.new.controllers().eq(r.old.controllers()), "种子 {seed}");
            for c in r.new.controllers() {
                let (new, old) = (r.new.state(c), r.old.state(c));
                // 所在区块以空的回来又被滤掉时，控制器已经没了，要等下次重查才撤销，此刻结果可以不同。
                if r.world.block(c).is_some_and(|b| b != AIR) {
                    assert_eq!(new, old, "种子 {seed} {c:?}");
                    compared += 1;
                    formed += usize::from(matches!(new, Some(Check::Formed(_))));
                } else if new != old {
                    assert!(matches!(old, Some(Check::Broken(_))));
                    kept += 1;
                }
            }
        }
    }
    assert!(compared > 5_000 && formed > 200, "{compared} {formed}");
    assert!(kept > 0, "随机序列应覆盖控制器不在场的差异");
}
