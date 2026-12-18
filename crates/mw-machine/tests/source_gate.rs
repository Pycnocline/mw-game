//! Source recipes: the gate decides how much a batch really pulls from the ground.
mod common;
use common::*;
use mw_machine::*;
use mw_world::BlockPos;
use std::sync::{Arc, RwLock};

const OIL: FluidId = 4;

/// A field with a fixed stock; remembers who asked.
struct Field {
    left: u32,
    asked: Vec<BlockPos>,
}

impl SourceGate for Field {
    fn draw(&mut self, pos: BlockPos, fluid: FluidId, wanted: u32) -> u32 {
        assert_eq!(fluid, OIL);
        self.asked.push(pos);
        let n = wanted.min(self.left);
        self.left -= n;
        n
    }
}

fn well() -> Recipe {
    Recipe {
        id: 5,
        min_tier: 0,
        inputs: vec![],
        outputs: vec![],
        fluids: FluidIo {
            outputs: vec![(OIL, 1_000)],
            source: true,
            ..Default::default()
        },
        modes: vec![Mode {
            duration_ms: 2_000,
            power: 20,
        }],
    }
}

fn rig(recipe: Recipe) -> (Plant, Arc<RwLock<Field>>) {
    let mut p = plant(100);
    let mut m = machine(3, 1, 0, 100).with_tanks(&[], &[10_000]);
    m.set_order(recipe, 1_000, 0).unwrap();
    let field = Arc::new(RwLock::new(Field {
        left: 2_500,
        asked: vec![],
    }));
    let gate: Gate = field.clone();
    m.set_gate(gate, BlockPos::new(3, 4, 5));
    p.add_machine(m);
    (p, field)
}

#[test]
fn a_well_yields_only_what_the_field_holds() {
    let (mut p, field) = rig(well());
    p.advance_to(20_000).unwrap();
    // 1,000 + 1,000 + 500, then nothing: a dry field gives empty batches.
    assert_eq!(p.machine(0).tanks_out[0].read().unwrap().amount(), 2_500);
    assert_eq!(field.read().unwrap().left, 0);
    assert!(field
        .read()
        .unwrap()
        .asked
        .iter()
        .all(|&q| q == BlockPos::new(3, 4, 5)));
}

#[test]
fn an_ordinary_recipe_never_asks_the_gate() {
    let mut r = well();
    r.fluids.source = false;
    let (mut p, field) = rig(r);
    p.advance_to(6_000).unwrap();
    assert!(field.read().unwrap().asked.is_empty());
    assert_eq!(p.machine(0).tanks_out[0].read().unwrap().amount(), 3_000);
}
