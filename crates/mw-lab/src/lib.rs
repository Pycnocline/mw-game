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
        id: "far-horizon",
        title: "超远视距",
        summary: "能看到两公里外的地形轮廓。远处的树是估出来的轮廓，不显示建筑。",
    },
    Experiment {
        id: "upscale-correct",
        title: "超分：修正网络",
        summary: "通用超分之后再过一遍小网络。要高档以上光影和 Vulkan；用不了时自动退回。",
    },
    Experiment {
        id: "upscale-general",
        title: "超分对比：通用",
        summary: "同样 50% 渲染，用通用超分。超分几项单选，游戏里按 F3+Y 切换。",
    },
    Experiment {
        id: "upscale-own",
        title: "超分对比：自研",
        summary: "同样 50% 渲染，用自研超分。",
    },
    Experiment {
        id: "upscale-a",
        title: "超分对比：A模型",
        summary: "和设置里的 A模型是同一个，放在这里方便当场对比。",
    },
];
