//! 实验功能的清单、开关状态和出错退回。
//!
//! 本包不依赖任何实验，也不依赖任何其他项目包。装配入口把实验清单交给 [`Session`]，
//! 实验代码只问自己是否启用。机制见 `docs/design/foundation/tech-lab.md`。
#![warn(missing_docs)]

mod session;

pub use session::{Experiment, Session};

/// 已登记的实验。新实验在这里加一行，实现放在自己的包里。
pub const EXPERIMENTS: &[Experiment] = &[
    Experiment {
        id: "occlusion-culling",
        title: "遮挡剔除",
        summary: "显卡判断区块是否被挡住，挡住的不画。需要支持间接多绘的显卡。",
    },
    Experiment {
        id: "radiance-cascades",
        title: "间接光",
        summary: "阳光和灯光在方块之间反弹。很吃显卡。",
    },
    Experiment {
        id: "far-horizon",
        title: "超远视距",
        summary: "能看到两公里外的地形轮廓。远处的树是估出来的轮廓，不显示建筑。",
    },
    Experiment {
        id: "frame-generation",
        title: "插帧",
        summary: "真实帧之间多送一张推算的画面。要打开超分，真实帧数在 56 以上才起作用。",
    },
];
