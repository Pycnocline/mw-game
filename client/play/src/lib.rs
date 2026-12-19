//! 体素世界里的一局游戏：世界生成、区块流式加载、玩家和方块编辑串成每帧一次的调用。
//!
//! 本包不含窗口、输入设备和 GPU。输入是 [`mw_player::FrameInput`]，输出是
//! [`FrameOutput`]：相机、要上传和释放的区块网格、准星目标与挖掘进度。
//! 桌面客户端只负责把输入采样进来、把输出交给渲染器。

mod access;
mod actors;
mod actors_save;
mod admin;
mod arrow_use;
mod blocks;
mod bucket_use;
mod conduits;
mod conduits_api;
mod containers;
mod containers_api;
mod containers_save;
mod creative;
mod drop_look;
mod environment;
mod falling;
mod fluid_pipes;
mod fluids;
mod game;
mod hunger;
mod industry;
mod industry_pipes;
mod industry_save;
mod labeler_use;
mod life;
mod look_extra;
mod look_info;
mod loose;
mod loose_api;
mod models;
mod output;
mod pick;
mod pipes;
mod placement;
mod production;
mod production_api;
pub use production_api::ProductionSnapshot;
mod registry_setup;
mod saving;
mod session_save;
mod state;
mod step_times;
mod survival;
mod tanks;
mod vault;
mod vault_api;
mod vault_disks;
mod vault_region;
mod vault_tools;
mod view_distance;
mod wells;

pub use actors::{WANDERER_KIND, WANDERER_SPEC};
pub use actors_save::{
    decode_actor_names, encode_actor_names, ACTORS_DOMAIN, ACTOR_CLOCK_DOMAIN, ACTOR_NAMES_DOMAIN,
};
pub use arrow_use::ARROW_ITEM;
pub use blocks::{Hotbar, HOTBAR_NAMES};
pub use conduits::{Conduits, LabelerAction};
pub use containers::{Containers, CHEST_SLOTS};
pub use creative::is_weapon;
pub use fluid_pipes::FluidPipes;
pub use game::{FrameOutput, VoxelGame};
pub use hunger::{level_key, level_of, HungerView, EAT_MS};
pub use industry::Industry;
pub use labeler_use::{LabelRequest, LABELER_ITEM};
pub use life::{Death, VitalsView};
pub use look_extra::{LookLine, LookProvider, LookTarget};
pub use look_info::LookInfo;
pub use models::conduit_group;
pub use mw_diet::Intensity;
/// 与当前工场和存档使用相同编号的桌面物品及配方表。
pub use mw_mod_machine::default_items;
pub use mw_vitals::DamageSource;
pub use mw_world::environment::{EnvironmentView, TimeOfDay, WeatherRegistry};
pub use pick::Pick;
pub use pipes::Pipes;
pub use survival::{Bindings, Hand, Mode, Survival};
pub use tanks::{Cell, Tanks, COLUMN_MAX};
pub use vault::{disk_for, VaultNet};
pub use vault_api::{VaultFilter, VaultLine};
pub use vault_disks::{disk_stack, stack_disk, RackUse, DISK_ENTRY};
pub use vault_region::REGION_ENTRY;

/// 管线标签名称的最大长度，界面据此限制输入。
pub use mw_logistics::tag_look::{TagLook, NAME_MAX};
