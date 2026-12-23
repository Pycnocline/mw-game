//! 物品、背包与合成的数据模型。不依赖窗口、图形或运行框架。
//!
//! 职责：物品定义与注册表、堆叠与增容倍数、玩家背包与各类槽位、合成与配方查询、
//! 生产流程图、背包扩容、整理与拿放规则、存档编码，以及若干工具与装备的数据规则。
//!
//! 不做：不绘制界面、不读取输入、不读写文件或网络，也不推进游戏时间；
//! 同样的输入得到同样的结果。
//!
//! 依赖边界：只依赖 `mw-enchant`（铭刻附魔纯规则与 `ench.v1`）、`mw-gear`（饰品槽的装备定义）
//! 和 `mw-payload`（附加数据的载荷与键），以及 `serde`、`serde_json`（数据表解析与存档）。
#![warn(missing_docs)]

pub mod armor;
mod catalog;
pub mod data;
pub mod enchant;
pub mod expand;
pub mod flow;
pub mod food;
/// 合成格：随身 2×2 与工作台 3×3 的摆放与配方匹配。
pub mod grid;
/// 固定格数的物品容器，背包、箱子等共用。
pub mod inventory;
pub mod item;
/// 配方查询：缺料计算、制作与用途列表、物品搜索。
pub mod lookup;
pub mod payload;
/// 玩家随身状态：背包、指针、手持格与各类槽位。
pub mod player;
pub mod player_armor;
pub mod player_trinkets;
pub mod recipe;
pub mod recipe_data;
/// 存档编码：物品按字符串标识写入，读回时重新解析编号。
pub mod save;
mod saved_order;
pub use saved_order::{decode_order, encode_order, ORDER_DOMAIN};
/// 背包整理：合并同种物品，按类别与标识排序。
pub mod sort;
pub mod stations;
pub mod tool;
pub mod tools_animated_doors_later;
pub mod tools_backpacks;
pub mod tools_block_variants_later_1;
pub mod tools_block_variants_later_2;
pub mod tools_catwalks_later;
pub mod tools_display_furniture_later;
pub mod tools_expedition_pack_later;
pub mod tools_floodlights_later;
pub mod tools_floor_markings_later;
pub mod tools_guide_pages_later;
pub mod tools_inventory_sorting;
pub mod tools_inventory_sorting_later;
pub mod tools_look_at_info_later;
pub mod tools_map_waypoints;
pub mod tools_map_waypoints_later;
pub mod tools_misc;
pub mod tools_misc_later_1;
pub mod tools_misc_later_2;
pub mod tools_puzzle_vaults_later;
pub mod tools_trophies_later;
pub mod tools_utility_blocks_later;
/// 鼠标拿放规则：左键、右键、拖动与 Shift 移动对格和指针的改动。
pub mod transfer;

pub use armor::{ArmorSlot, ArmorSpec, ArmorStats, ARMOR_KINDS, ARMOR_SLOTS, ARMOR_WEAR_KEY};
pub use catalog::Catalog;
pub use data::{DataId, ItemData};
pub use enchant::{PlayerProgress, ENCH_DATA_KEY};
pub use expand::Expand;
pub use food::Food;
pub use grid::Grid;
pub use inventory::Inventory;
pub use item::{Category, DataError, ItemDef, ItemId, ItemRegistry, ItemStack};
pub use player::PlayerInv;
pub use recipe::{Kind, Recipe, RecipeRegistry};
pub use stations::{FluidRecipe, StationBook};
pub use tool::{ToolKind, ToolSpec, TOOL_WEAR_KEY};
pub use transfer::Cursor;
