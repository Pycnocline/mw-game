//! “画面与光影”类的试玩场景。

use crate::{glass, scenes, Scene, Trial};
use mw_worldgen::Vista;

pub(super) const TRIALS: &[Trial] = &[
    Trial {
        id: "framegen",
        creative: true,
        flying: true,
        top_tier: true,
        items: &[],
        look: (0., -0.12),
        scene: Scene::Sweep(scenes::framegen),
    },
    Trial {
        id: "glass_kinds",
        creative: true,
        flying: false,
        top_tier: true,
        items: glass::GOODS,
        look: (0., 0.),
        scene: Scene::Flat(glass::build),
    },
    Trial {
        id: "global_light",
        creative: true,
        flying: false,
        top_tier: true,
        items: &[("cloth_red", 64), ("torch", 16)],
        look: (0., -0.1),
        scene: Scene::Flat(scenes::global_light),
    },
    Trial {
        id: "dawn_meadow",
        creative: true,
        flying: false,
        top_tier: true,
        items: &[],
        look: (0., 0.),
        scene: Scene::Vista(Vista::DawnMeadow),
    },
    Trial {
        id: "golden_village",
        creative: true,
        flying: false,
        top_tier: true,
        items: &[],
        look: (0., 0.),
        scene: Scene::Vista(Vista::GoldenVillage),
    },
    Trial {
        id: "rain_valley",
        creative: true,
        flying: false,
        top_tier: true,
        items: &[],
        look: (0., 0.),
        scene: Scene::Vista(Vista::RainValley),
    },
    Trial {
        id: "misty_river",
        creative: true,
        flying: false,
        top_tier: true,
        items: &[],
        look: (0., 0.),
        scene: Scene::Vista(Vista::MistyRiver),
    },
    Trial {
        id: "lantern_pond",
        creative: true,
        flying: true,
        top_tier: true,
        items: &[],
        look: (0., 0.),
        scene: Scene::Vista(Vista::LanternPond),
    },
];
