//! 工厂域：窗口里“放入机器、加燃料、取走成品”的意图、核对与暂存差量。
//!
//! 只依赖 `mw-runtime`，不认识机器、电网或管线：机器里有多少空位、多少库存由宿主经
//! [`FactoryRead`] 回答，真正改工厂状态也在宿主（`mw-factory-host`）。本包只回答
//! “这一步能不能做、实际件数多少、账怎么记”，并让这一步可编码（进交接日志）。
//! 设计见 `docs/design/foundation/factory-domain.md`。
//!
//! - [`FactoryDomain`]：实现 [`mw_runtime::action::Domain`]，意图见 [`Intent`]。
//! - [`FactoryStage`]：按序的已核对操作，可编码，重放时原样交给宿主。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod cover_spec;
mod domain;
pub mod frequency;
mod inline_spec;
mod notice;
mod op;
mod route_op;
mod route_program;
mod route_remote;
mod stage;
mod view;

pub use cover_spec::{cover_item, cover_item_key, parse_cover, CoverSpec, CoverWant, COVER_PREFIX};
pub use domain::{apply_in, check_in, FactoryDomain, Plan};
pub use inline_spec::{inline_item, parse_inline, InlineWant, INLINE_PREFIX};
pub use notice::{
    use_notice_code, use_notice_key, CREATIVE_NOTICES, DIODE_DEFAULT, DIODE_FLIPPED, KIT_NOTICES,
    LIMIT_NOTICES, LIMIT_STEPS, PRIORITY_NOTICES, REMOTE_CANCELLED, REMOTE_FAILED, REMOTE_PAIRED,
    REMOTE_SELECTED, REMOTE_UNPAIRED, SWITCH_CLOSED, SWITCH_OPEN, USE_NOTICES,
};
pub use op::{charge_item, parse_charge, CHARGE_PREFIX};
pub use op::{
    faces_item, filter_item, lane_item, limit_item, list_item, machine_tier, node_item,
    parse_faces, parse_filter, parse_lane, parse_limit, parse_list, parse_node, parse_recipe,
    parse_rule, parse_switch, parse_valve, recipe_item, rule_item, switch_item, tier_name,
    valve_item, FactoryOp, Intent, Kind, FILTER_PREFIX, LIMIT_PREFIX, LIST_PREFIX, NODE_PREFIX,
    RULE_PREFIX, SPECIMEN_LOG, SPECIMEN_REQUEST, USE_ITEM, VALVE_PREFIX,
};
pub use route_op::{parse_route, route_keys, RouteAdd, RouteOp, ROUTE_PREFIX};
pub use route_program::{
    decode_program, encode_program, PROGRAM_BYTES_MAX, PROGRAM_KEY, PROGRAM_LINES_MAX,
    PROGRAM_MAGIC,
};
pub use route_remote::{
    decode_bind, encode_bind, remote_order, RemoteError, BIND_KEY, ZONE_RADIUS,
};
pub use stage::{Applied, FactoryStage};
pub use view::FactoryRead;

/// 域名，与日志里工厂域的名字一致。
pub const FACTORY_ID: &str = "base:factory";

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "factory",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["factory"],
    domains: &[FACTORY_ID],
};
