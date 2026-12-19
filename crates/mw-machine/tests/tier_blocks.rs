//! 每个等级的连接件独占一个方块编号。

use mw_machine::register_machine_blocks;
use mw_world::{BlockRegistry, Registry};

#[test]
fn every_tier_of_every_conduit_is_its_own_block() {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    let mut seen = std::collections::BTreeSet::new();
    for stem in ["cable", "pipe", "fluid_pipe"] {
        for t in 0..=7 {
            let id = reg
                .lookup(&format!("base:{stem}_t{t}"))
                .unwrap_or_else(|| panic!("{stem}_t{t}"));
            assert!(seen.insert(id), "{stem}_t{t} shares an id");
            assert!(
                !reg.is_opaque(id) && reg.is_solid(id),
                "{stem}_t{t} is a thin solid connector"
            );
        }
    }
    assert_eq!(seen.len(), 24);
    // Old unsuffixed names are separate blocks that still exist.
    for old in ["cable", "pipe", "fluid_pipe"] {
        assert!(reg.lookup(&format!("base:{old}")).is_some());
    }
}
