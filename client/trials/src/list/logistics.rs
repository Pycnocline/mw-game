//! “仓储与指挥”类的试玩场景。

use crate::{monitor, scenes, storage, Scene, Trial};

pub(super) const TRIALS: &[Trial] = &[
    Trial {
        id: "storage",
        creative: false,
        flying: false,
        top_tier: false,
        items: &[
            ("vault_tool_pocket", 1),
            ("vault_tool_probe", 1),
            ("cobble", 32),
            ("conveyor", 8),
            ("robot_arm", 2),
            ("plank", 64),
            ("vault_disk_1", 1),
        ],
        look: (0., -0.3),
        scene: Scene::Flat(storage::storage),
    },
    Trial {
        id: "console",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[("dirt", 64), ("cobble", 64)],
        look: (0., -0.35),
        scene: Scene::Flat(scenes::console),
    },
    Trial {
        id: "monitor",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[("camera_probe", 4), ("monitor_screen", 16)],
        look: (0., 0.),
        scene: Scene::Flat(monitor::build),
    },
];
