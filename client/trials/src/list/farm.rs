//! “种植与养殖”类的试玩场景。

use crate::{farming, Scene, Trial};

pub(super) const TRIALS: &[Trial] = &[Trial {
    id: "crops",
    creative: false,
    flying: false,
    top_tier: false,
    items: &[
        ("wooden_hoe", 1),
        ("compost", 32),
        ("crop_stick", 16),
        ("seed_wheat", 16),
        ("seed_rye", 16),
        ("seed_rice", 16),
        ("seed_maize", 16),
        ("seed_carrot", 16),
        ("seed_cabbage", 16),
        ("seed_potato", 16),
        ("seed_bean", 16),
        ("seed_pumpkin", 16),
        ("seed_tomato", 16),
        ("seed_chili", 16),
        ("seed_melon", 16),
        ("seed_berry", 16),
    ],
    look: (0., -0.5),
    scene: Scene::Flat(farming::build),
}];
