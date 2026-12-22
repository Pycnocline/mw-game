//! 按格跟踪与整座重查的孪生对照：同一串编辑和区块进出下，事件、状态、清单、记忆逐步一致。
//! 结构大过报告上限、跨多个区块、带可空格，四个朝向都搭。

use mw_structure::{check, Blueprint, Cell, Check, Facing, PortKind, Slot, Structures, MAX_ISSUES};
use mw_world::{
    BlockAccess, BlockDef, BlockId, BlockPos, Chunk, ChunkPos, Registry, World, WorldEvent, AIR,
};
use std::collections::BTreeMap;

const AT: BlockPos = BlockPos::new(5, 1, 7);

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

fn ids() -> [BlockId; 5] {
    let mut reg = Registry::new();
    ["ctl", "shell", "port", "trim", "lit"].map(|n| {
        reg.register(BlockDef::solid(&format!("base:{n}"), 1))
            .unwrap()
    })
}

/// 84×6×10 的实心板去掉控制器那格，约五千格，超过报告上限；每 97 格一个可空外壳，每 131 格一个可空口。
fn blueprint() -> Blueprint {
    let [ctl, shell, port, trim, lit] = ids();
    let shell_at = |at, allowed: &[BlockId]| Cell {
        at,
        slot: Slot::Shell {
            allowed: allowed.to_vec(),
            optional: false,
        },
    };
    // 控制器那格也列在蓝图里，另有一格列了两次。
    let mut cells = vec![
        shell_at([0; 3], &[ctl, lit]),
        shell_at([1, 0, 0], &[shell, trim]),
    ];
    for x in -3..81 {
        for y in 0..6 {
            for z in 0..10 {
                if [x, y, z] == [0; 3] {
                    continue;
                }
                let i = cells.len();
                let slot = match () {
                    _ if i % 131 == 0 => Slot::Port {
                        kind: PortKind::Power,
                        allowed: vec![port],
                        optional: true,
                    },
                    _ => Slot::Shell {
                        allowed: vec![shell, trim],
                        optional: i % 97 == 0,
                    },
                };
                cells.push(Cell {
                    at: [x, y, z],
                    slot,
                });
            }
        }
    }
    Blueprint {
        id: "slab".into(),
        controllers: vec![ctl, lit],
        cells,
        telescope: None,
    }
}

struct Twin {
    world: World,
    away: BTreeMap<ChunkPos, Chunk>,
    cells: Structures,
    whole: Structures,
}

impl Twin {
    fn new(bp: &Blueprint) -> Twin {
        let (mut cells, mut whole) = (Structures::default(), Structures::default());
        cells.set_incremental_threshold(0);
        whole.set_incremental_threshold(usize::MAX);
        cells.add_blueprint(bp.clone());
        whole.add_blueprint(bp.clone());
        Twin {
            world: World::new(),
            away: BTreeMap::new(),
            cells,
            whole,
        }
    }

    /// 交给两边并逐项比较。
    fn deliver(&mut self, bp: &Blueprint, step: &str) {
        let events = self.world.drain_events();
        let loaded: Vec<ChunkPos> = events
            .iter()
            .filter_map(|e| match *e {
                WorldEvent::ChunkLoaded(c) => Some(c),
                _ => None,
            })
            .collect();
        let [a, b] = [&mut self.cells, &mut self.whole].map(|s| {
            for e in &events {
                if let WorldEvent::ChunkUnloaded(c) = *e {
                    s.on_chunk_unloaded(&self.world, c);
                }
            }
            let mut out = s.on_chunks_loaded(&self.world, &loaded);
            out.extend(s.on_events(&self.world, &events));
            out
        });
        // 同一批里又有区块流入又有改动时，整座重查在处理区块那一步就顺带看到了改动，
        // 按格的要到下一步 `on_events` 才看到：中途事件可以不同，最后的状态必须相同。
        let edited = |e: &WorldEvent| matches!(e, WorldEvent::BlockChanged { .. });
        if loaded.is_empty() || !events.iter().any(edited) {
            assert_eq!(a, b, "{step}");
        }
        assert_eq!(self.cells.state(AT), self.whole.state(AT), "{step}");
        // 整座重查的清单靠报告，超过上限就不全；按格的清单始终完整。
        match self.whole.state(AT) {
            Some(Check::Broken(r)) if r.total > MAX_ISSUES => {
                let plan = self.cells.plan(AT).unwrap();
                let wrong = plan.iter().filter(|c| !c.ok).count();
                assert!(wrong > MAX_ISSUES && wrong <= r.total, "{step} {wrong}");
            }
            _ => assert_eq!(self.cells.plan(AT), self.whole.plan(AT), "{step}"),
        }
        assert!(self.cells.shapes().eq(self.whole.shapes()), "{step}");
        for c in bp.cells.iter().step_by(7) {
            let p = AT.offset(c.at);
            let (a, b) = (
                self.cells.view(&self.world).block(p),
                self.whole.view(&self.world).block(p),
            );
            assert_eq!(a, b, "{step} {p:?}");
        }
    }

    fn unload(&mut self, c: ChunkPos) {
        if let Some(chunk) = self.world.remove_chunk(c) {
            self.away.insert(c, chunk);
        }
    }

    fn load(&mut self, c: ChunkPos) {
        if let Some(chunk) = self.away.remove(&c) {
            self.world.insert_chunk(c, chunk);
        }
    }
}

fn chunks(bp: &Blueprint, facing: Facing) -> Vec<ChunkPos> {
    let mut out: Vec<ChunkPos> = bp
        .cells
        .iter()
        .map(|c| AT.offset(facing.rotate(c.at)).chunk())
        .chain([AT.chunk()])
        .collect();
    out.sort();
    out.dedup();
    out
}

#[test]
fn building_breaking_and_streaming_match_the_full_check() {
    let bp = blueprint();
    let [ctl, shell, port, trim, lit] = ids();
    let (mut formed, mut capped) = (0, 0);
    for (seed, facing) in Facing::ALL.into_iter().enumerate() {
        let mut rng = Rng(seed as u64 + 1);
        let mut t = Twin::new(&bp);
        let all = chunks(&bp, facing);
        for &c in &all {
            t.world.insert_chunk(c, Chunk::filled(AIR));
        }
        t.world.set_block(AT, ctl);
        t.deliver(&bp, "空场");
        // 分批搭起来。
        let right = |c: &Cell| match &c.slot {
            _ if c.at == [0; 3] => ctl,
            Slot::Port { .. } => port,
            Slot::Shell { .. } => shell,
        };
        for (n, part) in bp.cells.chunks(311).enumerate() {
            for c in part {
                t.world.set_block(AT.offset(facing.rotate(c.at)), right(c));
            }
            t.deliver(&bp, &format!("搭第 {n} 批"));
        }
        assert!(matches!(t.cells.state(AT), Some(Check::Formed(_))));
        // 随机拆、换、补和区块进出。
        for step in 0..400 {
            for _ in 0..=rng.below(3) {
                let c = &bp.cells[rng.below(bp.cells.len())];
                let p = AT.offset(facing.rotate(c.at));
                match rng.below(8) {
                    0 => t.unload(all[rng.below(all.len())]),
                    1 | 2 => t.load(all[rng.below(all.len())]),
                    3 => {
                        t.world.set_block(p, [AIR, ctl, port, trim][rng.below(4)]);
                    }
                    4 if rng.below(3) == 0 => {
                        let to = [AIR, ctl, lit, lit][rng.below(4)];
                        t.world.set_block(AT, to);
                    }
                    _ => {
                        t.world.set_block(p, right(c));
                    }
                }
            }
            if rng.below(40) == 0 {
                all.iter().for_each(|&c| t.load(c));
                t.world.set_block(AT, ctl);
                for c in &bp.cells {
                    t.world.set_block(AT.offset(facing.rotate(c.at)), right(c));
                }
            }
            t.deliver(&bp, &format!("朝向 {facing:?} 第 {step} 步"));
            formed += usize::from(matches!(t.cells.state(AT), Some(Check::Formed(_))));
        }
        // 全部流出再逐块流入，这时错格远超报告上限。
        all.iter().for_each(|&c| t.unload(c));
        t.deliver(&bp, "全部流出");
        let mut fresh = Twin::new(&bp);
        fresh.away = std::mem::take(&mut t.away);
        for &c in &all {
            fresh.load(c);
            fresh.deliver(&bp, "逐块载入");
            if let Some(Check::Broken(r)) = fresh.cells.state(AT) {
                assert!(r.issues.len() <= MAX_ISSUES);
                capped += usize::from(r.total > MAX_ISSUES);
                assert_eq!(*r, {
                    let Check::Broken(full) = check(&bp, AT, &fresh.world) else {
                        panic!("整座检查应同样未成形");
                    };
                    full
                });
            }
        }
    }
    assert!(formed > 100 && capped > 0, "{formed} {capped}");
}
