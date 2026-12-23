//! 玩家最常做的事。场地：脚下是 y=-1 的石头台面，人站在原点那一格。

use crate::side::{Seen, Side};

/// 身前两格的台面中心。
const AHEAD: [i32; 3] = [0, -1, -2];
/// 那块台面的顶面中心。
const TOP: [f32; 3] = [0.5, 0.0, -1.5];
/// 台面上面那一格。
const ABOVE: [i32; 3] = [0, 0, -2];

fn done(side: &mut Side) -> Seen {
    side.see_bag();
    std::mem::take(&mut side.seen)
}

pub fn digging_a_block_collects_it(side: &mut Side) -> Seen {
    side.set(ABOVE, "base:dirt");
    side.aim([0.5, 0.5, -1.5]);
    side.dig(ABOVE);
    // 走过去把掉落捡起来。
    side.walk(8);
    side.see_block("挖掉后", ABOVE);
    side.see_count("dirt");
    done(side)
}

pub fn placing_a_block_uses_one(side: &mut Side) -> Seen {
    side.hold("stone", 3);
    side.aim(TOP);
    side.click();
    side.see_block("放下后", ABOVE);
    side.see_count("stone");
    done(side)
}

pub fn two_slabs_make_a_block(side: &mut Side) -> Seen {
    side.hold("plank_slab", 2);
    side.aim(TOP);
    side.click();
    side.see_block("一层半砖", ABOVE);
    side.aim([0.5, 0.5, -1.5]);
    side.click();
    side.see_block("两层半砖", ABOVE);
    side.see_count("plank_slab");
    done(side)
}

pub fn a_door_is_placed_and_opened(side: &mut Side) -> Seen {
    side.hold("wooden_door", 1);
    side.aim(TOP);
    side.click();
    side.see_block("门下半", ABOVE);
    side.see_block("门上半", [0, 1, -2]);
    side.see_count("wooden_door");
    side.aim([0.5, 0.8, -1.5]);
    side.click();
    side.see_block("开门后下半", ABOVE);
    side.see_block("开门后上半", [0, 1, -2]);
    done(side)
}

pub fn a_bucket_scoops_and_pours(side: &mut Side) -> Seen {
    // 水放在台面里一格深的坑里。
    side.set([0, -2, -2], "base:stone");
    side.set(AHEAD, "base:water");
    side.hold("bucket", 1);
    side.aim([0.5, -0.2, -1.5]);
    side.click();
    side.see_block("舀走后", AHEAD);
    side.see_count("bucket");
    side.see_count("bucket_water");
    side.aim([0.5, -0.9, -1.5]);
    side.click();
    side.see_block("倒回后", AHEAD);
    side.see_count("bucket");
    side.see_count("bucket_water");
    done(side)
}

pub fn a_torch_goes_on_the_floor(side: &mut Side) -> Seen {
    side.hold("torch", 2);
    side.aim(TOP);
    side.click();
    side.see_block("插下后", ABOVE);
    side.see_count("torch");
    done(side)
}

pub fn stairs_face_the_player(side: &mut Side) -> Seen {
    side.hold("plank_stairs", 1);
    side.aim(TOP);
    side.click();
    side.see_block("放下后", ABOVE);
    done(side)
}

pub fn a_drawer_uses_a_depth_kit(side: &mut Side) -> Seen {
    side.set(ABOVE, "base:drawer_1");
    side.hold("drawer_depth_kit", 2);
    side.aim([0.5, 0.5, -1.0]);
    side.click();
    side.see_count("drawer_depth_kit");
    done(side)
}

pub fn a_bed_takes_two_cells(side: &mut Side) -> Seen {
    side.hold("bed", 1);
    side.aim(TOP);
    side.click();
    side.see_block("床脚", ABOVE);
    side.see_block("床头", [0, 0, -3]);
    side.see_count("bed");
    done(side)
}

pub fn mining_stone_with_a_pickaxe(side: &mut Side) -> Seen {
    side.set(ABOVE, "base:stone");
    side.hold("wooden_pick", 1);
    side.aim([0.5, 0.5, -1.5]);
    side.dig(ABOVE);
    side.walk(8);
    done(side)
}

pub fn a_broken_door_comes_back(side: &mut Side) -> Seen {
    side.hold("wooden_door", 1);
    side.aim(TOP);
    side.click();
    side.aim([0.5, 0.5, -1.2]);
    side.dig(ABOVE);
    side.walk(8);
    side.see_block("拆掉后下半", ABOVE);
    side.see_block("拆掉后上半", [0, 1, -2]);
    side.see_count("wooden_door");
    done(side)
}

pub fn sand_falls_when_its_support_goes(side: &mut Side) -> Seen {
    side.set(ABOVE, "base:dirt");
    side.set([0, 1, -2], "base:sand");
    side.aim([0.5, 0.5, -1.0]);
    side.dig(ABOVE);
    side.frames(60);
    side.settle();
    side.see_block("原处", [0, 1, -2]);
    side.see_block("下面一格", ABOVE);
    done(side)
}

pub fn tilling_and_sowing(side: &mut Side) -> Seen {
    side.set(AHEAD, "base:dirt");
    side.hold("wooden_hoe", 1);
    side.aim(TOP);
    side.click();
    side.see_block("锄过", AHEAD);
    side.hold("seed_wheat", 3);
    side.aim(TOP);
    side.click();
    side.see_block("播下", ABOVE);
    side.see_count("seed_wheat");
    done(side)
}

pub fn a_campfire_takes_ore(side: &mut Side) -> Seen {
    side.set([0, -2, -2], "base:ore_iron");
    side.set(ABOVE, "base:campfire");
    side.hold("iron_ore", 2);
    side.aim([0.5, 0.25, -1.5]);
    side.click();
    side.see_block("撒进去后", ABOVE);
    side.see_count("iron_ore");
    done(side)
}
