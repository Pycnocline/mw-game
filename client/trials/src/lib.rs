//! 功能试玩场景：每个场景是一份现搭的超平坦存档，加上进场时要给玩家的状态。
//!
//! 对外只有场景表 [`TRIALS`] 和 [`build`]。名称、说明和进场提示不在这里写，
//! 界面按 `ui.trial.<标识>.name|desc|hint` 三个语言包键取。
//! 加一个场景：在 `scenes.rs`（或新文件）写搭建函数，在 [`TRIALS`] 加一行，补语言包。

mod creatures;
mod scenes;
mod storage;

use mw_play::{PackConfig, VoxelGame, WorldProfile};
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_worldgen::{vista::View, Vista, FLAT_PRESET};
use std::path::Path;

/// 一个试玩场景。
pub struct Trial {
    /// 稳定标识，也是存档目录名。
    pub id: &'static str,
    /// 进场时的模式：创造，否则生存。
    pub creative: bool,
    /// 进场时就在飞。
    pub flying: bool,
    /// 用最高档光影开局。
    pub top_tier: bool,
    /// 进场时放进背包的物品标识和数量。
    pub items: &'static [(&'static str, u32)],
    /// 进场时的朝向（偏航、俯仰），弧度；偏航 0 朝北。
    pub look: (f32, f32),
    scene: Scene,
}

#[derive(Clone, Copy)]
enum Scene {
    /// 在超平坦地面上搭。
    Flat(fn(&mut VoxelGame) -> Result<(), String>),
    /// 在超平坦地面上搭，进场后让玩家匀速左右平移，用来看插帧。
    Sweep(fn(&mut VoxelGame) -> Result<(), String>),
    /// 用光影验收景观。
    Vista(Vista),
}

/// 全部场景，按菜单里的顺序。
pub const TRIALS: &[Trial] = &[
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
        id: "vehicles",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (0., -0.1),
        scene: Scene::Flat(scenes::vehicles),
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
        id: "sky_towers",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[("lift_pad", 16), ("torch", 64), ("concrete", 64)],
        look: (0., 0.55),
        scene: Scene::Flat(scenes::sky_towers),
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
        id: "framegen",
        creative: true,
        flying: true,
        top_tier: true,
        items: &[],
        look: (0., -0.12),
        scene: Scene::Sweep(scenes::framegen),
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

impl Trial {
    /// 场景要求的竖直加载半径（区块）；缺省的范围够用时没有。
    pub fn vertical_view(&self) -> Option<i32> {
        (self.id == "sky_towers").then_some(mw_showcase::sky_towers::VIEW_CHUNKS)
    }

    /// 光影景观场景的固定机位、时刻、天气和视距；其他场景没有。
    pub fn view(&self) -> Option<View> {
        match self.scene {
            Scene::Vista(vista) => Some(vista.view()),
            Scene::Flat(_) | Scene::Sweep(_) => None,
        }
    }

    /// 进场后要不要让玩家匀速平移，并开着插帧。
    pub fn sweeps(&self) -> bool {
        matches!(self.scene, Scene::Sweep(_))
    }
}

/// 按标识找场景。
pub fn find(id: &str) -> Option<&'static Trial> {
    TRIALS.iter().find(|t| t.id == id)
}

/// 在 `dir` 里现搭场景 `id` 的存档；目录里原有的内容会被删掉，所以只能给试玩专用目录。
pub fn build(id: &str, dir: &Path) -> Result<(), String> {
    let trial = find(id).ok_or_else(|| format!("没有试玩场景 {id}"))?;
    if dir.exists() {
        std::fs::remove_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let setup = match trial.scene {
        Scene::Vista(vista) => return mw_showcase::vista::build(vista, dir),
        Scene::Flat(setup) | Scene::Sweep(setup) => setup,
    };
    let cfg = StreamConfig {
        radius_h: 3,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_with_preset(
        &Models::default(),
        Some(dir.to_path_buf()),
        1,
        cfg,
        WorldProfile::stable(),
        PackConfig::default(),
        FLAT_PRESET,
    )?;
    game.set_background_save()?;
    mw_showcase::ctx::hover(&mut game);
    setup(&mut game)?;
    game.set_time_hours(10.);
    game.save()
}
