//! Group `industry-structures-later`: shard coverage, hot ingots, the destroy
//! port, nitrogen and the shell window. Expected values come from the issue's
//! table (2,000 degrees; 20 batches per brick plus 5 with nitrogen).

use mw_content::{coverage, load_shard, shard_plan, Shard, ShardEntry};
use mw_structure::industry_structures_later::*;
use mw_structure::{check, Blueprint, Check};
use mw_world::{BlockDef, BlockPos, Chunk, ChunkPos, Registry, World, AIR};

const GROUP: &str = "industry-structures-later";

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/industry-structures-later/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry(s: &Shard, id: &str) -> ShardEntry {
    s.entries.iter().find(|e| e.id == id).unwrap().clone()
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    assert_eq!(s.group, GROUP);
    let plan = shard_plan(GROUP).unwrap();
    assert_eq!(plan.len(), 9);
    let cov = coverage(&s, &plan);
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
}

#[test]
fn metals_match_the_table() {
    let s = shard();
    for (id, tier, hard) in [("material:chromium", 3, 8), ("material:tungsten", 5, 9)] {
        let e = entry(&s, id);
        assert_eq!(e.tier, Some(tier), "{id}");
        assert_eq!(e.fields["hardness"], hard, "{id}");
        assert_eq!(e.fields["conductive"], false, "{id}");
    }
}

#[test]
fn recipes_from_2000_degrees_make_hot_ingots_that_only_cool() {
    // 1,999 degrees stays a plain ingot; 2,000 and 4,500 give hot ingots.
    assert_eq!(
        Product::of("iron", 1_999_000),
        Product::Ingot("iron".into())
    );
    let hot = Product::of("tungsten", 2_000_000);
    assert_eq!(hot, Product::Hot("tungsten".into()));
    assert_eq!(Product::of("tungsten", 4_500_000), hot);
    assert!(hot.fits(Place::Cooling));
    assert!(!hot.fits(Place::Other));
    // A plain ingot goes anywhere.
    assert!(Product::of("iron", 1_000_000).fits(Place::Other));
    // Cooling turns it back into the ingot of its own material.
    assert_eq!(hot.cool(), Product::Ingot("tungsten".into()));
    assert_eq!(
        Product::Ingot("iron".into()).cool(),
        Product::Ingot("iron".into())
    );
    let e = entry(&shard(), "base:hot_ingot");
    assert_eq!(e.fields["min_recipe_mdeg"], HOT_MDEG);
    assert_eq!(e.fields["fits_only"], "cooling_position");
}

#[test]
fn closed_void_port_stops_the_batch_open_one_destroys_the_excess() {
    let mut p = VoidPort::default();
    assert!(!p.enabled);
    // A batch of 100 into room 60: closed, the batch stops and logs nothing.
    assert_eq!(p.deliver(100, 60), Delivery::Blocked);
    assert!(p.log().is_empty());
    p.enabled = true;
    assert_eq!(
        p.deliver(100, 60),
        Delivery::Done {
            stored: 60,
            destroyed: 40
        }
    );
    // A batch that fits destroys nothing but still has a line.
    assert_eq!(
        p.deliver(50, 80),
        Delivery::Done {
            stored: 50,
            destroyed: 0
        }
    );
    assert_eq!(
        p.deliver(30, 0),
        Delivery::Done {
            stored: 0,
            destroyed: 30
        }
    );
    assert_eq!(p.log(), [40, 0, 30]);
    assert_eq!(p.destroyed_total(), 70);
    let e = entry(&shard(), "base:port_void");
    assert_eq!(e.fields["default_enabled"], false);
    assert_eq!(e.fields["ledger"], "order_destroy_loss");
}

#[test]
fn nitrogen_adds_five_batches_to_a_brick() {
    // Without nitrogen: 20 batches per brick, the 21st needs a second brick.
    let (mut plain, mut bricks) = (ShieldedLiner::default(), 1u64);
    for _ in 0..20 {
        plain.try_start(&mut bricks, false).unwrap();
    }
    assert_eq!((bricks, plain.bricks_used()), (0, 1));
    assert_eq!(plain.try_start(&mut bricks, false), Err(NoBrick));
    // With nitrogen on when the brick is taken: 25 batches on one brick.
    let (mut shielded, mut one) = (ShieldedLiner::default(), 1u64);
    for _ in 0..25 {
        shielded.try_start(&mut one, true).unwrap();
    }
    assert_eq!((one, shielded.bricks_used()), (0, 1));
    assert_eq!(shielded.try_start(&mut one, true), Err(NoBrick));
    // 100 batches take 4 shielded bricks (100 / 25) against 5 plain (100 / 20).
    let (mut a, mut b_a) = (ShieldedLiner::default(), 10u64);
    let (mut b, mut b_b) = (ShieldedLiner::default(), 10u64);
    for _ in 0..100 {
        a.try_start(&mut b_a, true).unwrap();
        b.try_start(&mut b_b, false).unwrap();
    }
    assert_eq!((a.bricks_used(), b.bricks_used()), (4, 5));
    assert_eq!(
        entry(&shard(), "base:nitrogen").fields["furnace_extra_batches"],
        5
    );
}

#[test]
fn venting_nitrogen_is_its_own_loss() {
    let mut loss = NitrogenLoss::default();
    let mut tank = 1_000u64;
    assert_eq!(loss.vent(&mut tank, 300), 300);
    assert_eq!(loss.vent(&mut tank, 900), 700);
    assert_eq!((tank, loss.vented_ml()), (0, 1_000));
    assert_eq!(
        entry(&shard(), "base:nitrogen").fields["vent_is_own_loss_line"],
        true
    );
}

#[test]
fn a_window_fills_a_shell_cell_without_changing_the_formed_check() {
    let mut reg = Registry::new();
    let mut def = |n: &str, t| reg.register(BlockDef::solid(n, t)).unwrap();
    let (ctl, shell, window, other) = (
        def("base:ctl", 1),
        def("base:shell", 2),
        def("base:shell_window", 3),
        def("base:other", 4),
    );
    let bp = Blueprint::from_json(
        r#"{"id":"box","controllers":["base:ctl"],"cells":[
        {"at":[-1,0,0],"blocks":["base:shell"]},{"at":[1,0,0],"blocks":["base:shell"]}]}"#,
        &reg,
    )
    .unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    let at = BlockPos::new(4, 4, 4);
    world.set_block(at, ctl);
    world.set_block(BlockPos::new(3, 4, 4), shell);
    world.set_block(BlockPos::new(5, 4, 4), window);
    // Without the rule a window is a wrong block; with it the structure forms.
    assert!(matches!(check(&bp, at, &world), Check::Broken(_)));
    let with = with_window(&bp, window);
    let Check::Formed(f) = check(&with, at, &world) else {
        panic!("window should fill a shell cell")
    };
    assert_eq!(f.cells.len(), 3);
    // Plain shell still forms it, and a block that is neither still breaks it.
    world.set_block(BlockPos::new(5, 4, 4), shell);
    assert!(matches!(check(&with, at, &world), Check::Formed(_)));
    world.set_block(BlockPos::new(5, 4, 4), other);
    assert!(matches!(check(&with, at, &world), Check::Broken(_)));
    // Asking twice does not add the window twice.
    assert_eq!(with_window(&with, window), with);
}
