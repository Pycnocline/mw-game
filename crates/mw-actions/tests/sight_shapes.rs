//! 视线核对按实际形状：整格挡住，薄方块旁边看得过去，可点选的非实心植物能被瞄准但不能隔墙挖。

use mw_actions::reach::{check_sight_shaped, terrain_sight, Sight};
use mw_mod_terrain::{BlockPos, BreakSpec, TerrainRead};
use mw_runtime::action::Reject;
use mw_world::state::Aabb;
use mw_world::{sight_boxes, BlockDef, BlockId, Registry};

const EYE: [f32; 3] = [0.5, 0.5, 0.5];
const TARGET: [i32; 3] = [4, 0, 0];

struct MockTerrain {
    solid: Vec<BlockPos>,
    selectable: Vec<BlockPos>,
}

impl TerrainRead for MockTerrain {
    fn block(&self, _pos: BlockPos) -> Option<BlockId> {
        Some(BlockId(0))
    }
    fn chunk_rev(&self, _chunk: [i32; 3]) -> Option<u64> {
        Some(0)
    }
    fn break_spec(&self, _block: BlockId) -> Option<BreakSpec> {
        None
    }
    fn solid(&self, pos: BlockPos) -> bool {
        self.solid.contains(&pos)
    }
    fn selectable(&self, pos: BlockPos) -> bool {
        self.solid.contains(&pos) || self.selectable.contains(&pos)
    }
    fn sight_boxes(&self, pos: BlockPos) -> Vec<Aabb> {
        if self.solid.contains(&pos) {
            vec![Aabb::FULL]
        } else {
            Vec::new()
        }
    }
    fn block_id(&self, _name: &str) -> Option<BlockId> {
        None
    }
}

fn see(between: Vec<Aabb>) -> bool {
    let boxes = move |p: [i32; 3]| match p {
        TARGET => vec![Aabb::FULL],
        [2, 0, 0] => between.clone(),
        _ => Vec::new(),
    };
    check_sight_shaped(EYE, TARGET, Sight::Block, &boxes).is_ok()
}

#[test]
fn glass_blocks_the_view_while_a_cable_core_does_not() {
    let mut reg = Registry::new();
    let mut glass = BlockDef::solid("t:glass", 0);
    glass.opaque = false;
    let glass = reg.register(glass).unwrap();
    assert_eq!(sight_boxes(&reg, glass), [Aabb::FULL]);
    assert!(!see(sight_boxes(&reg, glass)));
    assert!(see(vec![Aabb::new([11; 3], [21; 3])]));
}

#[test]
fn partial_boxes_keep_cell_faces_and_shrink_inner_ones() {
    let mut reg = Registry::new();
    let mut door = BlockDef::solid("t:door", 0);
    door.shape = reg.intern_shape(vec![Aabb::new([0, 0, 0], [32, 32, 6])]);
    let door = reg.register(door).unwrap();
    assert_eq!(sight_boxes(&reg, door), [Aabb::new([0; 3], [32, 32, 5])]);
}

#[test]
fn selectable_non_solid_flora_can_be_aimed_but_not_through_walls() {
    let aimed = [TARGET];
    let flora = MockTerrain {
        solid: vec![],
        selectable: vec![TARGET],
    };
    let boxes = terrain_sight(&flora, &aimed);
    assert_eq!(
        check_sight_shaped(EYE, TARGET, Sight::Block, &boxes),
        Ok(())
    );

    let walled = MockTerrain {
        solid: vec![[2, 0, 0]],
        selectable: vec![TARGET],
    };
    let walled_boxes = terrain_sight(&walled, &aimed);
    assert_eq!(
        check_sight_shaped(EYE, TARGET, Sight::Block, &walled_boxes),
        Err(Reject::NoLineOfSight)
    );

    let non_selectable = MockTerrain {
        solid: vec![],
        selectable: vec![],
    };
    let empty_boxes = terrain_sight(&non_selectable, &aimed);
    assert_eq!(
        check_sight_shaped(EYE, TARGET, Sight::Block, &empty_boxes),
        Err(Reject::NoLineOfSight)
    );
}
