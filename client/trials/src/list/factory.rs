//! “工厂厂区”类的试玩场景。

use crate::{scenes, Scene, Trial};

pub(super) const TRIALS: &[Trial] = &[
    Trial {
        id: "nuclear",
        creative: true,
        flying: true,
        top_tier: false,
        items: &[],
        look: (0., -0.2),
        scene: Scene::Flat(scenes::nuclear),
    },
    Trial {
        id: "battery",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (std::f32::consts::FRAC_PI_2, -0.1),
        scene: Scene::Flat(scenes::battery),
    },
    Trial {
        id: "car",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[("vehicle_kit_car", 1), ("vehicle_kit_truck", 1)],
        look: (-0.4, 0.),
        scene: Scene::Flat(scenes::car),
    },
    Trial {
        id: "car_campus",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[("vehicle_kit_car", 1), ("vehicle_kit_digger", 1)],
        look: (0., 0.1),
        scene: Scene::Flat(scenes::car_campus),
    },
    Trial {
        id: "alum",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (std::f32::consts::FRAC_PI_2, -0.1),
        scene: Scene::Flat(scenes::alum),
    },
    Trial {
        id: "refinery",
        creative: true,
        flying: true,
        top_tier: false,
        items: &[],
        look: (1.31, -0.2),
        scene: Scene::Flat(scenes::refinery),
    },
];
