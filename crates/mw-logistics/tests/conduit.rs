use mw_logistics::conduit::{block_name, parse, ConduitBlocks, Family};
use mw_world::{BlockDef, BlockRegistry, Registry};

#[test]
fn names_round_trip_for_every_family_and_tier() {
    for f in Family::ALL {
        for t in 0..=7 {
            assert_eq!(parse(&block_name(f, t)), Some((f, t)));
        }
    }
    assert_eq!(block_name(Family::FluidPipe, 3), "base:fluid_pipe_t3");
}

#[test]
fn legacy_names_are_tier_zero_and_junk_is_rejected() {
    assert_eq!(parse("base:pipe"), Some((Family::ItemPipe, 0)));
    assert_eq!(parse("base:fluid_pipe"), Some((Family::FluidPipe, 0)));
    assert_eq!(parse("base:cable"), Some((Family::Cable, 0)));
    for bad in [
        "base:pipe_t8",
        "base:pipe_t",
        "base:pipe_t01",
        "base:pipe_x1",
        "base:pipes",
        "base:stone",
        "pipe_t1",
        "base:cable_t-1",
    ] {
        assert_eq!(parse(bad), None, "{bad}");
    }
}

#[test]
fn registry_scan_only_finds_registered_tiers() {
    let mut reg = Registry::new();
    let a = reg.register(BlockDef::solid("base:pipe_t0", 1)).unwrap();
    let b = reg.register(BlockDef::solid("base:pipe_t3", 2)).unwrap();
    let c = reg.register(BlockDef::solid("base:fluid_pipe", 3)).unwrap();
    let d = reg.register(BlockDef::solid("base:stone", 4)).unwrap();
    let blocks = ConduitBlocks::from_registry(&reg);
    assert_eq!(blocks.get(a), Some((Family::ItemPipe, 0)));
    assert_eq!(blocks.get(b), Some((Family::ItemPipe, 3)));
    assert_eq!(blocks.get(c), Some((Family::FluidPipe, 0)));
    assert_eq!(blocks.get(d), None);
    assert_eq!(blocks.ids(Family::ItemPipe), vec![a, b]);
    assert!(blocks.ids(Family::Cable).is_empty());
    assert_eq!(reg.lookup("base:pipe_t5"), None);
}
