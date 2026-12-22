//! 方块状态与形状接线：把 `mw_items` 里门、活板、栅栏门、布帘等规则模块接到方块表。
//!
//! 状态就是方块编号：每个可开合的方块有“关”（占位阶段已登记的编号，保持不变）和
//! “开”（`<名>_open`，末尾追加）两个编号，开合就是换编号，区块存储与存档不需要额外状态。
//! 形状由资源包的 `parts` 给出（盒子 1/32 格精度），碰撞走 `Shape::Parts` 的主体盒子，
//! 所以门是薄板而不是整格。开关规则与世界读写分在 [`toggle`]，宿主只传入钥匙、信号与受阻人数。
//! 家具、奖杯台、走道件与灯具只换外形（[`SHAPED`]）：编号不变，不遮挡邻格，贴墙件与吸顶灯不挡路。
//! 宝库谜题见 [`puzzles`]：电路板导线转向与谜题灯通电同样换编号，裂纹墙顶地用镐凿开。
//! 联机时服务端按 [`interact`] 裁决同一套右键规则，按 [`door_boxes`] 的薄板核对移动与视线。
//! 实用方块见 [`utility`]：升降台、弹跳垫与门铃的宿主无关部分。
//! 暂定数值与时间一律取规则模块常量，本模块不含计时：开合是离散状态，动画只在客户端。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod door_boxes;
mod interact;
mod openable;
pub mod puzzles;
mod shaped;
mod small;
mod toggle;
pub mod utility;

pub use door_boxes::door_boxes;
pub use interact::{interact, interactive, passable, refusal, InteractCtx, Write};
pub use openable::{
    find, has_collision, open_blocks, open_name, Kind, Openable, Phase, OPENABLES, OPEN_SUFFIX,
    SALOON_KEY,
};
pub use shaped::{Shaped, SHAPED};
pub use small::{is_small, SMALL};
pub use toggle::{toggle, Outcome, UseCtx};

/// 玩法包静态清单。本模块不拥有运行期系统，也没有存档域：状态写在方块编号里。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "blocks",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["blocks"],
    domains: &[],
};
