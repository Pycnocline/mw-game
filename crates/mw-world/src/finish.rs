//! 方块的附加画法：坡面连草、蓬松树叶、装饰草与两格高的植物。由资源包按方块名开启，规则与存档不读它。

use crate::block::{BlockId, BlockRegistry};
use crate::coords::Face;

/// 一种方块的附加画法。默认全关，网格与没有这个字段时一致。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BlockFinish {
    /// 侧面外侧低一格的方块也开了此项时，这个侧面整面改用顶面贴图，台阶状的坡看起来连成一片。
    pub joins_slope: bool,
    /// 蓬松树叶：近处在露出的方块上加几张伸出方块的叶簇，值为叶簇贴图的逻辑编号。
    /// 叶簇贴图画的是 2×2 格的范围。
    pub bushy: Option<u32>,
    /// 地表方块上只画不存的装饰草，见 [`Cover`]。
    pub cover: Option<Cover>,
    /// 十字植物上方空着时改画两格高的整株，见 [`Tall`]。仍只占一格，规则与点选不变。
    pub tall: Option<Tall>,
    /// 立体花瓣：近处在十字花草的花头上加两圈斜立的花瓣。
    pub petals: Option<Petals>,
}

impl BlockFinish {
    /// 有没有只在近处画的面片；有的话，玩家走近或走远时所在区块要重建网格。
    pub fn near_only(&self) -> bool {
        self.bushy.is_some() || self.petals.is_some()
    }
}

/// 两格高的整株。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tall {
    /// 贴图的逻辑编号，贴图画 2×2 格的范围。
    pub texture: u32,
    /// 脚下的地表给了 [`Cover::high`] 时改用它，草色就和地面接得上。
    pub suits_ground: bool,
    /// 最高长到多少（1/16 方块，至多 32），最矮是它的七成。
    pub height: u8,
}

/// 装饰草：地表方块上方立几片草，只影响画面。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cover {
    /// 草片贴图的逻辑编号。贴图画 2×2 格的范围，上下两半各是一条 2 格宽、1 格高的草。
    pub texture: u32,
    /// 长草的格子占多少，255 为全满。
    pub amount: u8,
    /// 长在这种地表上的两格高草用的贴图，见 [`Tall::suits_ground`]。
    pub high: Option<u32>,
}

/// 花头的画法。贴图和叶簇一样大，分成 4×4 小格，每格画一片花瓣，花瓣根在下。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Petals {
    /// 贴图的逻辑编号。
    pub texture: u32,
    /// 用第几格，0 到 15，先横后竖。
    pub cell: u8,
    /// 花瓣根离地的高度，单位 1/16 方块。
    pub height: u8,
}

/// 生成网格时的细节选择，由调用方按距离和设置决定。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MeshDetail {
    /// 画叶簇和立体花瓣，并省去树叶之间看不见的面。
    pub bushy_leaves: bool,
    /// 装饰草的档位：0 不画，1 稀疏且每丛一片，2 较密，3 全部。
    pub cover: u8,
}

/// `id` 朝 `face` 的面该用的贴图。`below_front` 查这个侧面外侧低一格的方块，
/// 只有开了连坡的方块才会去查；两边都开时侧面改用顶面贴图。
pub(crate) fn face_texture(
    registry: &dyn BlockRegistry,
    id: BlockId,
    face: Face,
    below_front: impl FnOnce() -> BlockId,
) -> u32 {
    let Some(def) = registry.def(id) else {
        return 0;
    };
    let side = face.axes().0[1] == 0;
    let joined = def.finish.joins_slope
        && side
        && registry
            .def(below_front())
            .is_some_and(|d| d.finish.joins_slope);
    let shown = if joined { Face::PosY } else { face };
    def.textures[Face::ALL.iter().position(|&f| f == shown).unwrap()]
}
