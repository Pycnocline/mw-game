//! “巨型建筑”类的试玩场景。

use crate::{scenes, Scene, Trial};

pub(super) const TRIALS: &[Trial] = &[
    Trial {
        id: "forge",
        creative: true,
        flying: true,
        top_tier: false,
        items: &[],
        look: (0., 0.),
        scene: Scene::Flat(scenes::forge),
    },
    Trial {
        id: "sky_towers",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[("lift_pad", 16), ("torch", 64), ("concrete", 64)],
        look: (0., 0.55),
        scene: Scene::Flat(scenes::sky_towers),
    },
];
