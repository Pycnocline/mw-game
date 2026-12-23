//! 库网的宿主胶水：一个世界里的盘架与盘、工艺卡、订单、导入导出口和它们的存档域。
//!
//! 单机（`mw-play`）与独立服务端共用本包，规则只写一次；宿主只负责喂世界事件、按游戏时间
//! 推进订单、存取存档域，并决定界面上的名称。本包是编排层（与 `mw-factory-host` 同层）：
//! 订单送料收料要用工厂状态，所以依赖 `mw-factory-host`；不含窗口、网络、图形和玩家背包。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod bulk;
mod cabinets;
mod cards;
mod disks;
mod external;
mod fluid_ports;
mod gear;
mod keep;
mod machine_ports;
mod net;
mod op;
mod order;
mod pocket;
mod ports;
mod providers;
mod remote;
mod remote_page;
mod remote_plan;
mod signal_port;
mod stock;
mod suspects;
pub mod tools;
mod web_view;
pub use web_view::WebTerminal;

pub use bulk::BulkView;
pub use cabinets::{slot_items, CABINET_BLOCK};
pub use cards::{
    assembled, card_of, card_stack, read_card, written_card, Cell, ItemNames, PatternDraft,
    PatternError, CARD_ENTRY,
};
pub use disks::{disk_stack, stack_disk, RackUse, DISK_ENTRY};
pub use external::{box_put, box_stock, box_take};
pub use fluid_ports::{Tanked, PORT_FLUID_ML};
pub use gear::{BagMove, Carried, DraftNames, GearEnv, GearOp};
pub use keep::MAX_KEEPS;
pub use mw_mod_vault::disk_for;
pub use mw_rack::{Slot, Tier, Totals};
pub use mw_rack_site::CabinetView;
pub use mw_vault::channels::Verdict;
pub use net::VaultNet;
pub use op::{VaultOp, MAX_MOVE_QTY, MAX_ORDER_QTY, VAULT_CURSOR};
pub use order::{OrderState, OrderView, PlanRow, PlanView};
pub use pocket::{
    distance_squared, in_reach_of_point, POCKET_CHARGE, POCKET_ITEM, POCKET_RADIUS, POINT_BLOCK,
};
pub use ports::{PortUse, PORT_BATCH, PORT_PERIOD_MS};
pub use providers::{CardView, ProviderView};
pub use remote::{RemoteLine, RemoteOrder, TerminalView, MAX_LINES};
pub use remote_page::{Named, RemoteCabinet, RemoteCard, RemoteDisk, RemotePage, RemoteProvider};
pub use remote_plan::{PlanAsk, RemotePlan, RemotePlanRow};
pub use signal_port::SIGNAL_BLOCK;
pub use stock::DiskUse;
