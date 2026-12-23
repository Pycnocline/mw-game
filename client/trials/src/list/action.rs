//! “生物与爆炸”类的试玩场景。

use crate::{creatures, scenes, Scene, Trial};

pub(super) const TRIALS: &[Trial] = &[
    Trial {
        id: "creatures",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[("wooden_sword", 1)],
        look: (0., -0.2),
        scene: Scene::Flat(creatures::build),
    },
    Trial {
        id: "blast",
        creative: false,
        flying: false,
        top_tier: false,
        items: &[("torch", 8), ("tnt", 32)],
        look: (0., 0.),
        scene: Scene::Flat(scenes::blast),
    },
    Trial {
        id: "blast_1k",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[("torch", 1)],
        look: (0., -0.5),
        scene: Scene::Flat(scenes::blast_1k),
    },
    Trial {
        id: "blast_10k",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[("torch", 1)],
        look: (0., -0.5),
        scene: Scene::Flat(scenes::blast_10k),
    },
    Trial {
        id: "blast_50k",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[("torch", 1)],
        look: (0., -0.5),
        scene: Scene::Flat(scenes::blast_50k),
    },
];
