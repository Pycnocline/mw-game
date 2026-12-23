//! 重复放置同方块与非实心占用格核对。

use super::{place, Host};
use crate::*;
use mw_runtime::{Domain, Reject};
use mw_world::Coord;
use mw_world::{BlockDef, BlockId, BlockRegistry, StateInfo, StateKind, AIR};

/// 模拟单机/服务端两种视图的最小只读地形。
struct ModeHost {
    inner: Host,
    solid_plant: bool,
    plant: BlockId,
    torch: BlockId,
    water: BlockId,
    slab: BlockId,
    full_slab: BlockId,
}

impl ModeHost {
    fn new(solid_plant: bool) -> Self {
        let mut inner = Host::new(&[[0, 0, 0]]);
        let mut plant_def = BlockDef::solid("base:lavender", 0);
        plant_def.solid = false;
        plant_def.break_ms = 0;
        let plant = inner.reg.register(plant_def).unwrap();
        let torch = inner.id("base:torch_floor");
        let mut water_def = BlockDef::solid("base:water", 0);
        water_def.solid = false;
        water_def.liquid = true;
        water_def.break_ms = 0;
        let water = inner.reg.register(water_def).unwrap();
        let slab_def = BlockDef::solid("base:slab_test", 0);
        let slab = inner
            .reg
            .register_stateful(slab_def, StateKind::Slab)
            .unwrap();
        let full_slab = BlockId(slab.0 + 2);
        Self {
            inner,
            solid_plant,
            plant,
            torch,
            water,
            slab,
            full_slab,
        }
    }
}

impl TerrainRead for ModeHost {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        self.inner.block(pos)
    }
    fn chunk_rev(&self, chunk: [Coord; 3]) -> Option<u64> {
        self.inner.chunk_rev(chunk)
    }
    fn break_spec(&self, block: BlockId) -> Option<BreakSpec> {
        self.inner.break_spec(block)
    }
    fn solid(&self, pos: BlockPos) -> bool {
        let Some(b) = self.block(pos) else {
            return false;
        };
        if b == self.plant {
            return self.solid_plant;
        }
        self.inner.reg.is_solid(b)
    }
    fn replaceable(&self, pos: BlockPos) -> bool {
        self.block(pos) == Some(self.plant)
    }
    fn liquid(&self, pos: BlockPos) -> bool {
        self.block(pos) == Some(self.water)
    }
    fn block_id(&self, name: &str) -> Option<BlockId> {
        self.inner.block_id(name)
    }
    fn stacked(&self, pos: BlockPos, face: u8, block: BlockId) -> Option<BlockId> {
        let _ = face;
        (self.block(pos) == Some(self.slab) && block == self.slab).then_some(self.full_slab)
    }
}

#[test]
fn duplicate_place_onto_same_block_is_rejected_for_both_view_styles() {
    for solid_plant in [true, false] {
        let mut h = ModeHost::new(solid_plant);
        let stone = h.inner.id("base:stone");
        let at = [2, 2, 2];
        h.inner.set(at, h.plant);
        assert_eq!(
            TerrainDomain::check(&h, &place(at, h.plant)).unwrap_err(),
            Reject::Invalid("目标格已是相同方块")
        );
        // 用不同方块替换可替换花草仍应通过。
        let ok = TerrainDomain::check(&h, &place(at, stone)).unwrap();
        assert_eq!(ok.plan.sets, vec![(at, stone)]);
        // 空气格放花草仍应通过。
        assert_eq!(
            TerrainDomain::check(&h, &place([3, 2, 2], h.plant))
                .unwrap()
                .plan
                .sets,
            vec![([3, 2, 2], h.plant)]
        );
    }
}

#[test]
fn non_replaceable_non_solid_blocks_reject_overwrite_while_liquids_allow_different_blocks() {
    let mut h = ModeHost::new(false);
    let stone = h.inner.id("base:stone");
    let at = [4, 2, 2];
    h.inner.set(at, h.torch);
    assert_eq!(
        TerrainDomain::check(&h, &place(at, stone)).unwrap_err(),
        Reject::Invalid("目标格已被占用")
    );
    assert_eq!(
        TerrainDomain::check(&h, &place(at, h.torch)).unwrap_err(),
        Reject::Invalid("目标格已是相同方块")
    );
    h.inner.set(at, h.water);
    assert_eq!(
        TerrainDomain::check(&h, &place(at, h.water)).unwrap_err(),
        Reject::Invalid("目标格已是相同方块")
    );
    assert_eq!(
        TerrainDomain::check(&h, &place(at, stone))
            .unwrap()
            .plan
            .sets,
        vec![(at, stone)]
    );
}

#[test]
fn slab_stack_still_succeeds() {
    let mut h = ModeHost::new(false);
    let at = [5, 2, 2];
    h.inner.set(at, h.slab);
    let checked = TerrainDomain::check(
        &h,
        &Intent::Stack {
            pos: at,
            face: 2,
            block: h.slab,
            expect: None,
        },
    )
    .unwrap();
    assert_eq!(checked.plan.sets, vec![(at, h.full_slab)]);
    let _ = StateInfo {
        first: h.slab,
        kind: StateKind::Slab,
        index: 0,
    };
    let _ = AIR;
}
