//! “载具与远行”类的试玩场景。

use crate::{scenes, Scene, Trial};

pub(super) const TRIALS: &[Trial] = &[
    Trial {
        id: "vehicles",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (0., -0.1),
        scene: Scene::Flat(scenes::vehicles),
    },
    Trial {
        id: "voyage",
        creative: false,
        flying: false,
        top_tier: false,
        items: &[
            ("iron_pick", 1),
            ("coke", 128),
            ("voyage_drill", 2),
            ("voyage_mast", 4),
            ("voyage_strut", 8),
            ("voyage_cargo_console", 1),
            ("voyage_pad", 9),
            ("voyage_rail", 12),
            ("voyage_pod", 1),
        ],
        look: (0., -0.1),
        scene: Scene::Flat(scenes::voyage),
    },
];
