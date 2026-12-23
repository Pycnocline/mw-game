//! 看生物的场景：几种敌怪和牲畜放在有矮墙、石柱和深坑的场地里。

use crate::scenes::{at, fill, stand};
use mw_play::MOB_WANDERER_KIND;
use mw_play::{VoxelGame, ANIMAL_DAIRY_KIND, ANIMAL_FLEECE_KIND, ANIMAL_FOWL_KIND};
use mw_runtime::Residency;

/// 放出的生物：种类和相对出生点的 `(x, z)`。
const CAST: [(&str, i32, i32); 10] = [
    ("base:fauna_work_hound", 2, -5),
    ("base:mount", -7, -7),
    (MOB_WANDERER_KIND, -3, -8),
    ("base:mob_wanderer_ranged", 3, -9),
    (MOB_WANDERER_KIND, 0, -14),
    ("base:mob_shocker", -7, -13),
    ("base:mob_blinker", 7, -12),
    (ANIMAL_DAIRY_KIND, -11, -7),
    (ANIMAL_FOWL_KIND, 11, -7),
    (ANIMAL_FLEECE_KIND, -11, -11),
];

pub(crate) fn build(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    // 一道矮墙、几根石柱和一个深坑，看它们怎么绕。
    fill(game, -4..=4, 1..=2, -11..=-11, "cobble")?;
    for x in [-9, -5, 5, 9] {
        fill(game, x..=x, 1..=3, -16..=-16, "cobble")?;
    }
    fill(game, 10..=15, -2..=0, -18..=-12, "air")?;
    stand(game, 0, 0)?;
    for (kind, x, z) in CAST {
        let p = at(x, 1, z);
        let feet = [p.x * 1_000 + 500, p.y * 1_000, p.z * 1_000 + 500];
        game.spawn_actor_kind(kind, feet, Some(Residency::Persistent))
            .ok_or_else(|| format!("放不出 {kind}"))?;
    }
    Ok(())
}
