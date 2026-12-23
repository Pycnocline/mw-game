//! “魔法”类的试玩场景。

use crate::{infusion, rites, Scene, Trial};

pub(super) const TRIALS: &[Trial] = &[
    Trial {
        id: "ritual",
        creative: false,
        flying: false,
        top_tier: false,
        items: &[("herb_bundle", 16), ("ritual_circle_mark", 16)],
        look: (0., -0.4),
        scene: Scene::Flat(rites::build),
    },
    Trial {
        id: "infusion",
        creative: false,
        flying: false,
        top_tier: false,
        items: &[
            ("quartz", 8),
            ("glass", 16),
            ("log", 16),
            ("iron_ingot", 16),
        ],
        look: (0., -0.45),
        scene: Scene::Flat(infusion::build),
    },
];
