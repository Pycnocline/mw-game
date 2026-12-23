//! 与逐格查树的朴素建网逐项对照。
use super::super::BusBlock;
use super::*;
use crate::bodies::Bodies;
use mw_world::{coord, BlockId, Chunk, Coord, World, WorldEvent, AIR};
use std::collections::BTreeMap;

const WIRES: [BlockId; 3] = [BlockId(1), BlockId(2), BlockId(3)];
const SWITCH: BlockId = BlockId(4);
const TRANSFORMER: BlockId = BlockId(5);
const DIODE: BlockId = BlockId(6);
const LINE: BlockId = BlockId(7);
const TERMINAL: BlockId = BlockId(8);
const REMOTE: BlockId = BlockId(9);

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) % n
    }

    // 跨过区块接缝和负坐标，盒子小到多数格子有邻居。
    fn cell(&mut self) -> BlockPos {
        BlockPos::new(
            coord(self.below(9) as i32 - 5),
            coord(self.below(5) as i32 + 13),
            coord(self.below(9) as i32 - 4),
        )
    }
}

fn map() -> CableMap {
    let mut m = CableMap::default();
    for (i, id) in WIRES.into_iter().chain([SWITCH]).enumerate() {
        m.register(
            id,
            CableKind {
                rated_tier: 1 + i as u8 % 3,
                capacity: 60 + 7 * i as u64,
            },
        );
    }
    m.register_switch(SWITCH);
    m.register_transformer(TRANSFORMER, 2);
    m.register_diode(DIODE);
    m.register_bus(
        LINE,
        BusBlock::Line {
            capacity: 900,
            relay: true,
        },
    );
    m.register_bus(TERMINAL, BusBlock::Terminal { tier: 2 });
    m.register_bus(REMOTE, BusBlock::Remote);
    m
}

/// 节点与电缆链路的定义：坐标升序编号，每格依次看 x、y、z 正向的邻格。
fn naive(m: &CableMap, terminals: &[BlockPos]) -> (Vec<Link>, BTreeMap<BlockPos, usize>, usize) {
    let wires = &m.wires.at;
    let index: BTreeMap<_, _> = wires.keys().enumerate().map(|(i, &p)| (p, i)).collect();
    let mut links = Vec::new();
    for (&pos, kind) in wires {
        for face in [Face::PosX, Face::PosY, Face::PosZ] {
            let next = pos.neighbor(face);
            let Some(other) = wires.get(&next) else {
                continue;
            };
            if m.switches.is_open(pos) || m.switches.is_open(next) {
                continue;
            }
            links.push(Link {
                a: index[&pos],
                b: index[&next],
                kind: LinkKind::Cable {
                    rated_tier: kind.rated_tier.min(other.rated_tier),
                },
                capacity: kind.capacity.min(other.capacity),
            });
        }
    }
    let mut nodes = index.len() + m.bus.nodes(0).len();
    let mut attach = BTreeMap::new();
    let mut sorted = terminals.to_vec();
    sorted.sort();
    for pos in sorted {
        let near = Face::ALL.iter().find_map(|&f| index.get(&pos.neighbor(f)));
        let node = near.copied().unwrap_or_else(|| {
            nodes += 1;
            nodes - 1
        });
        attach.insert(pos, node);
    }
    (links, attach, nodes)
}

fn check(m: &CableMap, terminals: &[BlockPos]) {
    let built = m.build_network(terminals, &Bodies::default());
    let (links, attach, nodes) = naive(m, terminals);
    assert_eq!(built.net.links[..links.len()], links);
    assert!(built.net.links[links.len()..]
        .iter()
        .all(|l| !matches!(l.kind, LinkKind::Cable { .. }) || l.a >= m.len()));
    assert_eq!(built.net.attach, attach);
    assert_eq!(built.net.nodes, nodes);
    for (node, &pos) in m.wires.at.keys().enumerate() {
        assert_eq!(built.index.get(pos), Some(node));
    }
}

#[test]
fn random_edits_and_reloads_match_the_plain_definition() {
    for seed in 1..=8 {
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15_u64.wrapping_mul(seed));
        let mut m = map();
        let mut world = World::new();
        let chunks: [ChunkPos; 8] = std::array::from_fn(|i| {
            ChunkPos::new(
                (i & 1) as Coord - 1,
                coord(((i >> 1) & 1) as i32),
                (i >> 2) as Coord - 1,
            )
        });
        for c in chunks {
            world.insert_chunk(c, Chunk::default());
        }
        world.drain_events();
        let palette = [
            AIR,
            WIRES[0],
            WIRES[1],
            WIRES[2],
            WIRES[0],
            SWITCH,
            TRANSFORMER,
            DIODE,
            LINE,
            TERMINAL,
            REMOTE,
        ];
        for step in 0..40 {
            for _ in 0..1 + rng.below(40) {
                let block = palette[rng.below(palette.len() as u64) as usize];
                world.set_block(rng.cell(), block);
            }
            let mut events = world.drain_events();
            if step % 3 == 0 {
                // 离线期间改动的区块，只收到装载事件，不逐格通知。
                events = chunks.map(WorldEvent::ChunkLoaded).to_vec();
            }
            m.apply(&world, &events);
            m.toggle_switch(rng.cell());
            let _ = m.pair_remote(rng.cell(), rng.cell());
            // 重复位置也按原规则编号。
            let terminals: Vec<_> = (0..rng.below(30)).map(|_| rng.cell()).collect();
            check(&m, &terminals);
            // 有时攒几轮改动再跟上。
            if rng.below(3) > 0 {
                m.refresh_skeleton();
                check(&m, &terminals);
            }

            // 增量记录必须等于从实际方块一次登记的结果。
            let mut cold = map();
            cold.apply(&world, &chunks.map(WorldEvent::ChunkLoaded));
            assert_eq!(m.wires.at, cold.wires.at);
            assert_eq!(
                m.positions().collect::<Vec<_>>(),
                cold.positions().collect::<Vec<_>>()
            );
        }
    }
}

#[test]
fn cursor_finds_every_present_cell_and_no_other_after_long_jumps() {
    let cells: Vec<_> = (0..500).map(|x| BlockPos::new(x * 2, 0, 0)).collect();
    let index = CableIndex(cells);
    for stride in [1, 2, 3, 17, 400] {
        let mut cursor = index.cursor();
        for x in (-5..1_010).step_by(stride) {
            let pos = BlockPos::new(x, 0, 0);
            assert_eq!(cursor.seek(pos), index.get(pos), "{x}");
            assert_eq!(cursor.seek(pos), index.get(pos), "{x}");
        }
    }
    assert_eq!(
        CableIndex::default().cursor().seek(BlockPos::new(0, 0, 0)),
        None
    );
}

#[test]
fn a_few_edits_reuse_the_kept_cables_and_match_the_plain_definition() {
    let mut spliced = 0;
    for seed in 1..=300 {
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15_u64.wrapping_mul(seed));
        let mut m = map();
        for _ in 0..rng.below(400) {
            let kind = CableKind {
                rated_tier: rng.below(3) as u8,
                capacity: 50 + rng.below(3),
            };
            m.wires.set(rng.cell(), Some(kind));
        }
        m.refresh_skeleton();
        for _ in 0..20 {
            for _ in 0..rng.below(6) {
                let kind = CableKind {
                    rated_tier: rng.below(3) as u8,
                    capacity: 50 + rng.below(3),
                };
                m.wires.set(rng.cell(), (rng.below(2) == 0).then_some(kind));
            }
            spliced += usize::from(m.kept.is_some() && !m.wires.touched.is_empty());
            m.refresh_skeleton();
            check(&m, &[]);
        }
    }
    assert!(spliced > 4_000, "{spliced}");
}
