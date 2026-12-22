//! 出发时带走哪些、留下哪些，以及车上挖放以后的重量。
mod common;
use common::{Yard, CAR, FLOOR};
use mw_fleet::Heading;
use mw_world::{BlockPos, AIR};

#[test]
fn stones_doors_and_torches_on_deck_come_along_but_the_ground_stays() {
    let mut y = Yard::new();
    let core = y.car(CAR);
    let (stone, torch, planks) = (y.id("base:stone"), y.id("base:torch"), y.id("base:planks"));
    let deck = core.offset([0, 1, -1]);
    y.set(deck, stone);
    y.set(deck.offset([0, 1, 0]), torch);
    // 立在地上的火把，还有它旁边的木板，都挨着车却不是车上的。
    let beside = BlockPos::new(CAR.x + 4, FLOOR + 1, CAR.z);
    y.set(beside, torch);
    y.set(beside.offset([1, 0, 0]), planks);
    let before = y.count();
    let key = y.launch(core, Heading::North).unwrap();
    let space = y.spaces.get(key).unwrap();
    assert_eq!(space.get(BlockPos::new(0, 1, -1)), stone);
    assert_eq!(space.get(BlockPos::new(0, 2, -1)), torch);
    assert_eq!(y.world.block_or_air(beside), torch);
    assert_eq!(y.block(CAR.x, FLOOR, CAR.z), y.id("base:grass"));
    let aboard = y.spaces.get(key).unwrap().cells().len();
    // 石头不在 `count` 里，上了车才算进来。
    assert_eq!(y.count() + aboard, before + 1);
}

#[test]
fn a_block_added_or_dug_aboard_moves_the_weight() {
    let mut y = Yard::new();
    let core = y.car(CAR);
    let key = y.launch(core, Heading::North).unwrap();
    y.run(1.0);
    let was = y.fleet.status(key).unwrap().mass;
    let at = BlockPos::new(2, 1, 0);
    let stone = y.id("base:stone");
    for (block, heavier) in [(stone, true), (AIR, false)] {
        y.spaces.get_mut(key).unwrap().set(at, block);
        let done = y.fleet.edited(&mut y.spaces, &y.catalog, key, at);
        assert!(done.is_some());
        let now = y.fleet.status(key).unwrap().mass;
        assert_eq!(now > was + 0.1, heavier, "{was} {now}");
    }
}
