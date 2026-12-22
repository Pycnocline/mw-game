//! 可开合方块的名单：键、种类、材质与开合后是否仍挡路。

use mw_items::tools_animated_doors_later::Material;

/// “开”状态方块名的后缀。
pub const OPEN_SUFFIX: &str = "_open";

/// 开合规则的种类，决定走哪一套规则。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 门、活板、栅栏门、栅栏闸：木的徒手可开，钢的需信号或钥匙。
    Door,
    /// 推拉门与卷帘门：开总能成功，关时有实体在内则受阻。
    Sliding,
    /// 布帘：右键开合，只影响视线，不影响碰撞。
    Curtain,
}

/// 状态阶段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// 关着。
    Closed,
    /// 开着。
    Open,
}

/// 一个可开合的方块。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Openable {
    /// 去掉 `base:` 的键，也是放置物品名。
    pub key: &'static str,
    /// 规则种类。
    pub kind: Kind,
    /// 材质（只有 [`Kind::Door`] 用）。
    pub material: Material,
}

const fn o(key: &'static str, kind: Kind, material: Material) -> Openable {
    Openable {
        key,
        kind,
        material,
    }
}

/// 全部可开合方块，顺序固定：“开”状态方块按此顺序在末尾追加。
pub const OPENABLES: [Openable; 11] = [
    o("door_wood", Kind::Door, Material::Wood),
    o("door_steel", Kind::Door, Material::Steel),
    o("hatch_wood", Kind::Door, Material::Wood),
    o("hatch_steel", Kind::Door, Material::Steel),
    o("fence_gate_wood", Kind::Door, Material::Wood),
    o("fence_gate_steel", Kind::Door, Material::Steel),
    o("door_bars", Kind::Door, Material::Steel),
    o("door_sliding", Kind::Sliding, Material::Wood),
    o("door_shutter", Kind::Sliding, Material::Wood),
    o("curtain", Kind::Curtain, Material::Wood),
    o("cleanroom_door", Kind::Sliding, Material::Wood),
];

/// 键对应的“开”状态方块全名，如 `base:door_wood_open`。
pub fn open_name(key: &str) -> String {
    format!("base:{key}{OPEN_SUFFIX}")
}

/// 全部“开”状态方块全名，按 [`OPENABLES`] 顺序。
pub fn open_blocks() -> Vec<String> {
    OPENABLES.iter().map(|o| open_name(o.key)).collect()
}

/// 按方块全名找出条目与状态阶段；不是可开合方块返回 `None`。
pub fn find(name: &str) -> Option<(&'static Openable, Phase)> {
    let key = name.strip_prefix("base:")?;
    let (key, phase) = match key.strip_suffix(OPEN_SUFFIX) {
        Some(k) => (k, Phase::Open),
        None => (key, Phase::Closed),
    };
    OPENABLES.iter().find(|o| o.key == key).map(|o| (o, phase))
}

/// 该方块是否有碰撞：布帘开合都不挡，其余关着挡、开着只剩门板仍挡。
pub fn has_collision(o: &Openable) -> bool {
    o.kind != Kind::Curtain
}

/// 半高双开摆门：推过即开、不接信号，没有状态也没有碰撞，只有外形。
pub const SALOON_KEY: &str = "door_saloon";
