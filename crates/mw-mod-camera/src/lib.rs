//! 监控探头与监控屏：各是一格一个站点的接线模块，规则与设置文本都在这里，单机与服务端共用。
//!
//! 探头定义一个视体：朝向（六个方向）加视距三档（8、16、32 格）。通电时画面可看，断电后画面变黑，
//! 站点记住断电前最后一次有电的游戏时刻，供网页显示“最后画面于某时刻”。被破坏时拆除回执带出名称与
//! 视距，宿主据此发告警。本模块只管探头自己的状态，不读世界、不渲染；视体内的方块与机器由后续的
//! 帧编码包负责（见 `docs/design/web/cctv.md`）。
//!
//! 站点命令（宿主发 `<操作> x y z <参数>`）：
//! `config 设置文本`、`power 0|1 游戏毫秒`（通电带这次通电的时刻，断电带最后一次有电的时刻）。
//! 设置文本（统一的设置命令，物品名位置）：`camera:facing=2,range=16,name=东门`，字段可省略，
//! `name=` 必须放最后，其后的整段都是名称。电量只由宿主按电网状态用 `power` 喂入，本模块不看电网。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod manifest;
mod screen;
mod site;
mod spec;
mod wall;

pub use manifest::MANIFEST;
pub use screen::{Binding, Screen, ScreenView, SCREEN_BLOCK, SCREEN_ID};
pub use site::{draw_of, Camera, CameraView, Lost, CAMERA_ID, NAME_MAX, RANGES};
pub use spec::{encode_spec, parse_spec, Spec, SPEC_PREFIX};
pub use wall::{layout, next_binding, right_of, Panel, Placed};

/// 探头方块。
pub const CAMERA_BLOCK: &str = "base:camera_probe";

/// 朝向个数：北、东、南、西、上、下。方块的状态变体序号与之一致。
pub const FACINGS: u8 = 6;

use mw_runtime::sites::{SiteViews, Sites};
use mw_runtime::{BuildError, Builder, Module};

/// 按坐标读各探头的视图。
pub type CameraSnapshot = SiteViews<CameraView>;

/// 探头站点模块，供站点宿主装入。
pub struct CameraModule;

impl Module for CameraModule {
    fn id(&self) -> &'static str {
        CAMERA_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", [CAMERA_BLOCK.to_owned()])?;
        b.system(Sites::<Camera>::new(b.seed()))
    }
}

/// 按坐标读各监控屏的视图。
pub type ScreenSnapshot = SiteViews<ScreenView>;

/// 监控屏站点模块，和 [`CameraModule`] 一起装入。
pub struct ScreenModule;

impl Module for ScreenModule {
    fn id(&self) -> &'static str {
        SCREEN_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.ids("block", [SCREEN_BLOCK.to_owned()])?;
        b.system(Sites::<Screen>::new(b.seed()))
    }
}
