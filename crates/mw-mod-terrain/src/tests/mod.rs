//! 地形域测试：放置、移除、门两半、过期修订。编码兼容与确定性见 `codec`。

mod body;
mod codec;
mod door;

use crate::*;
use mw_runtime::action::Stage;
use mw_runtime::{Domain, Reject, Scope, ScopeKey};
use mw_sandbox::{bed, doors};
use mw_world::{BlockDef, BlockId, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry, AIR};
use std::collections::BTreeMap;

pub(super) struct Host {
    pub(super) reg: Registry,
    pub(super) chunks: BTreeMap<ChunkPos, Chunk>,
    pub(super) state: TerrainState,
}

impl Host {
    pub(super) fn new(loaded: &[[i32; 3]]) -> Self {
        let mut reg = Registry::new();
        reg.register(BlockDef::solid("base:stone", 0)).unwrap();
        mw_sandbox::blocks::register_basic_blocks(&mut reg).unwrap();
        doors::register_door_blocks(&mut reg).unwrap();
        bed::register_bed_block(&mut reg).unwrap();
        let chunks = loaded
            .iter()
            .map(|c| (ChunkPos::new(c[0], c[1], c[2]), Chunk::default()))
            .collect();
        Self {
            reg,
            chunks,
            state: TerrainState::default(),
        }
    }

    pub(super) fn id(&self, name: &str) -> BlockId {
        self.reg.lookup(name).unwrap()
    }

    fn split(pos: BlockPos) -> (ChunkPos, LocalPos) {
        let c = chunk_of(pos);
        let l = pos.map(|v| v.rem_euclid(mw_world::CHUNK_SIZE) as u8);
        (
            ChunkPos::new(c[0], c[1], c[2]),
            LocalPos::new(l[0], l[1], l[2]),
        )
    }

    /// check → apply → commit 的完整一步。
    pub(super) fn run(&mut self, intent: Intent, now: u64) -> Result<Vec<[i32; 3]>, Reject> {
        let checked = TerrainDomain::check(&*self, &intent)?;
        let mut stage = TerrainStage::default();
        TerrainDomain::apply(&*self, &mut stage, &checked.plan)?;
        let bytes = stage.encode();
        let stage = TerrainStage::decode(&bytes).unwrap();
        let mut state = std::mem::take(&mut self.state);
        let touched = commit(self, &mut state, &stage, now);
        self.state = state;
        Ok(touched)
    }
}

impl TerrainRead for Host {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        let (c, l) = Self::split(pos);
        self.chunks.get(&c).map(|ch| ch.get(l))
    }
    fn chunk_rev(&self, c: [i32; 3]) -> Option<u64> {
        self.chunks
            .contains_key(&ChunkPos::new(c[0], c[1], c[2]))
            .then(|| self.state.rev(c))
    }
    fn break_spec(&self, block: BlockId) -> Option<BreakSpec> {
        break_spec_from(&self.reg, block, |_| None)
    }
    fn solid(&self, pos: BlockPos) -> bool {
        self.block(pos).is_some_and(|b| self.reg.is_solid(b))
    }
    fn block_id(&self, name: &str) -> Option<BlockId> {
        self.reg.lookup(name)
    }
    fn body(&self, block: BlockId) -> Option<mw_world::Body> {
        self.reg.body(block).cloned()
    }
}

impl TerrainWrite for Host {
    fn set(&mut self, pos: BlockPos, block: BlockId) {
        let (c, l) = Self::split(pos);
        self.chunks.get_mut(&c).unwrap().set(l, block);
    }
}

pub(super) fn place(pos: BlockPos, block: BlockId) -> Intent {
    Intent::Place {
        pos,
        block,
        expect: None,
    }
}

#[test]
fn place_then_remove_bumps_chunk_revision() {
    let mut h = Host::new(&[[0, 0, 0]]);
    let stone = h.id("base:stone");
    let at = [1, 2, 3];
    assert_eq!(h.run(place(at, stone), 10).unwrap(), vec![[0, 0, 0]]);
    assert_eq!(h.block(at), Some(stone));
    assert_eq!(h.state.rev([0, 0, 0]), 1);
    assert_eq!(h.state.placements, 1);
    assert_eq!(
        place_err(&mut h, at, stone),
        Reject::Invalid("目标格已被占用")
    );
    h.run(
        Intent::Remove {
            pos: at,
            expect: Some(1),
        },
        20,
    )
    .unwrap();
    assert_eq!(h.block(at), Some(AIR));
    assert_eq!(h.state.rev([0, 0, 0]), 2);
    assert_eq!(
        TerrainDomain::check(
            &h,
            &Intent::Remove {
                pos: at,
                expect: None
            }
        )
        .unwrap_err(),
        Reject::Missing
    );
    let changes = h.state.take_changes();
    assert_eq!(
        changes.iter().map(|c| c.at_ms).collect::<Vec<_>>(),
        [10, 20]
    );
    assert!(h.state.take_changes().is_empty());
}

pub(super) fn place_err(h: &mut Host, at: BlockPos, b: BlockId) -> Reject {
    TerrainDomain::check(&*h, &place(at, b)).unwrap_err()
}

#[test]
fn unloaded_air_and_unbreakable_are_rejected() {
    let mut h = Host::new(&[[0, 0, 0]]);
    let stone = h.id("base:stone");
    assert_eq!(place_err(&mut h, [100, 0, 0], stone), Reject::Missing);
    assert_eq!(
        place_err(&mut h, [0, 0, 0], AIR),
        Reject::Invalid("放置的方块无效")
    );
    assert_eq!(
        place_err(&mut h, [0, 0, 0], BlockId(9999)),
        Reject::Invalid("放置的方块无效")
    );
    // 空气方块本身不可破坏；放进一格 `UNBREAKABLE` 的方块再移除。
    let mut reg_h = Host::new(&[[0, 0, 0]]);
    let mut def = BlockDef::solid("base:bedrock", 0);
    def.break_ms = mw_world::UNBREAKABLE;
    let rock = reg_h.reg.register(def).unwrap();
    reg_h.run(place([0, 0, 0], rock), 0).unwrap();
    assert_eq!(
        TerrainDomain::check(
            &reg_h,
            &Intent::Remove {
                pos: [0, 0, 0],
                expect: None
            }
        )
        .unwrap_err(),
        Reject::Invalid("方块不可破坏")
    );
}

#[test]
fn stale_chunk_pin_is_rejected_with_chunk_scope() {
    let mut h = Host::new(&[[0, 0, 0]]);
    let stone = h.id("base:stone");
    h.run(place([0, 0, 0], stone), 1).unwrap();
    let err = TerrainDomain::check(
        &h,
        &Intent::Place {
            pos: [1, 0, 0],
            block: stone,
            expect: Some(0),
        },
    )
    .unwrap_err();
    assert_eq!(
        err,
        Reject::Stale {
            scope: Scope {
                domain: "base:terrain",
                key: ScopeKey::Chunk([0, 0, 0])
            },
            expected: 0,
            actual: 1
        }
    );
    let ok = TerrainDomain::check(
        &h,
        &Intent::Place {
            pos: [1, 0, 0],
            block: stone,
            expect: Some(1),
        },
    )
    .unwrap();
    assert_eq!(ok.reads, ok.writes);
    assert_eq!(ok.reads[0].rev, 1);
    assert!(ok.ledger.0.is_empty());
}

#[test]
fn bed_places_as_a_single_block() {
    let h = Host::new(&[[0, 0, 0]]);
    let bed = h.id(bed::BED_BLOCK);
    assert_eq!(
        TerrainDomain::check(&h, &place([2, 2, 2], bed))
            .unwrap()
            .plan
            .sets
            .len(),
        1
    );
}
