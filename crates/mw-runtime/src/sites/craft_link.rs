//! 站点与箱子之间的“请求—答复”接口：站点不碰物品库存，只把“从哪个箱子取什么、放回什么”
//! 排成请求，宿主原子地办完（料不够或放不下就整单不动），再用站点命令 `crafted 批次` 答复。

use crate::BlockPos;

/// 一单待办的取料出货。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CraftRequest {
    /// 提出请求的站点位置。
    pub pos: BlockPos,
    /// 取料与放产物的箱子位置。
    pub chest: BlockPos,
    /// 要消耗的（物品登记键，件数）。
    pub inputs: Vec<(String, u32)>,
    /// 产出的（物品登记键，件数）。
    pub output: (String, u32),
    /// 批次号，答复时原样带回；站点据此拒绝重复答复。
    pub batch: u32,
}

/// 视图实现它，宿主据此取请求，按站点位置升序。
pub trait CraftRequests {
    /// 当前等着取料的请求。
    fn craft_requests(&self) -> Vec<CraftRequest>;
}

/// 只认贴着自己的箱子的站点：不知道自己在哪，只说要什么。宿主按位置把四个水平邻格各当一次箱子，
/// 办成一处就停。
pub trait BesideChest {
    /// 现在等着办的一单：要消耗的、产出的和批次号；没有为 `None`。
    #[allow(clippy::type_complexity)]
    fn chest_order(&self) -> Option<(Vec<(String, u32)>, (String, u32), u32)>;
}

/// 从贴着它的箱子取燃料或原料的站点视图。宿主取到后发 `store 物品 件数`。
pub trait FedByChest {
    /// 现在想要的物品（不带 `base:`）与各自至多几件，按优先顺序。
    fn wanted(&self) -> Vec<(&'static str, u32)>;
}
