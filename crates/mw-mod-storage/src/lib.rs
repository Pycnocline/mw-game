//! 储能结构的接线模块：成形的储能阵列在电网里登记成一个储能，存量随存档保留。
//!
//! 结构由 `mw-structure` 的 [`mw_structure::array_blueprint`] 蓝图识别，成形后这里负责入网：
//!
//! - 控制器位置不带电网端子；每个真能量口都入网，共用一份储能存量
//!   （`mw_machine::Factory::set_site_terminals_for`），功率上限最大的口记存量、定整座充放上限，
//!   其余是它的附加端口，各口电网互不导通。容量与自放电按已装单元累加，不随口数变化，
//!   单元要外壳够档（一代三档、二代五档、三代七档），不够档的单元不计；
//! - 口的档位和宽度取自口方块名；兼作壳格的口位放着外壳时不算口；
//! - 默认只收富余的免费能量，按控制器可改成“全部来源”（[`StorageSite::set_charge_from_any`]），
//!   那时燃料发电机也为充电运行；设置随存档保留，拆掉控制器就清掉；
//! - 结构失效、改建时存量按控制器位置保留，修好后接回，容量变小则截到新容量；
//! - 只依赖电网的游戏时间结算，本模块不读时钟；存档域由宿主持有，按控制器位置记存量。
//!
//! [`PumpedSite`] 是抽水蓄能站（控制器、机组、上水库），见 `pumped` 模块说明。
//!
//! 只依赖底座与规则库：`mw-machine`、`mw-power`、`mw-structure`、`mw-gridstore`、`mw-world`。
//! 宿主把结构识别的结果以闭包交给 [`StorageSite::apply`]。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod parts;
mod pumped;
mod save;
mod site;

pub use parts::{Part, Parts};
pub use pumped::{PumpedReadout, PumpedSite};
pub use site::StorageSite;

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "storage",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["storage"],
    domains: &["workshop_storage", "workshop_pumped"],
};
