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
        id: "steam",
        creative: false,
        flying: false,
        top_tier: false,
        items: &[("coal", 64), ("copper_ore", 64)],
        look: (0.3, -0.2),
        scene: Scene::Flat(crate::steam::build),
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
        id: "ship_campus",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[("vehicle_kit_boat", 2)],
        look: (0.7, 0.1),
        scene: Scene::Flat(scenes::ship_campus),
    },
    Trial {
        id: "port",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (2.2, 0.1),
        scene: Scene::Flat(scenes::port),
    },
    Trial {
        id: "water",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (-0.7, 0.05),
        scene: Scene::Flat(scenes::water),
    },
    Trial {
        id: "solar",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (-0.7, 0.05),
        scene: Scene::Flat(scenes::solar),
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
        id: "glass",
        creative: false,
        flying: false,
        top_tier: false,
        items: &[],
        look: (std::f32::consts::FRAC_PI_2, -0.1),
        scene: Scene::Flat(glass),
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
    Trial {
        id: "copper",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (std::f32::consts::FRAC_PI_2, 0.),
        scene: Scene::Flat(copper),
    },
    Trial {
        id: "catalyst",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (0., 0.15),
        scene: Scene::Flat(scenes::catalyst),
    },
    Trial {
        id: "pcb",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (0., -0.1),
        scene: Scene::Flat(pcb),
    },
];

/// 玻璃厂房样板，备好料正在出玻璃。进场站在过道西头朝东看。
fn glass(game: &mut mw_play::VoxelGame) -> Result<(), String> {
    scenes::running_hall(game, "glass-hall", [3, 1, 14])
}

/// 铜厂房样板，备好料正在出铜线和铜箔。进场站在门内过道上朝东看。
fn copper(game: &mut mw_play::VoxelGame) -> Result<(), String> {
    scenes::running_hall(game, "copper-hall", [6, 1, 13])
}

/// 电路板厂房，备好料正在出控制板。进场站在南墙外的洁净门前，朝北看进去。
fn pcb(game: &mut mw_play::VoxelGame) -> Result<(), String> {
    scenes::running_hall(game, "pcb-hall", [30, 1, 30])
}
