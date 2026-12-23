//! “魔法”类的试玩场景。

use crate::{burners, infusion, life, rites, textile, wand, Scene, Trial};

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
    Trial {
        id: "burners",
        creative: false,
        flying: false,
        top_tier: false,
        items: &[("stone_powder", 64), ("straw", 64), ("cable", 32)],
        look: (0., -0.45),
        scene: Scene::Flat(burners::build),
    },
    Trial {
        id: "wand",
        creative: false,
        flying: false,
        top_tier: false,
        items: &[
            ("wand_t1", 1),
            ("wand_focus_mend", 1),
            ("wand_focus_grow", 1),
        ],
        look: (0., -0.4),
        scene: Scene::Flat(wand::build),
    },
    Trial {
        id: "life_altar",
        creative: false,
        flying: false,
        top_tier: false,
        items: &[("organic_waste", 32), ("stone", 16), ("quartz", 8)],
        look: (0., -0.45),
        scene: Scene::Flat(life::build),
    },
    Trial {
        id: "textile",
        creative: false,
        flying: false,
        top_tier: false,
        items: &[("cloth", 24), ("iron_ore", 8), ("copper_ore", 8)],
        look: (0., -0.4),
        scene: Scene::Flat(textile::build),
    },
];
