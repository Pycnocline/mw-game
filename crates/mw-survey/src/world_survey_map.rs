//! 勘测图内容组（world-survey-map）：露头外观、勘测镐记录、勘测台读写勘测卷、
//! 队伍信标合并与随身勘测图的标记列表。全程整数，只用调用方传入的游戏毫秒。
use crate::{Layer, SiteKey, SiteKind};

/// 露头在玩家图层上的外观：未知主矿时是通用露头，知识等级达到 1 后显示主矿。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcrop {
    /// 主矿尚未勘测到时的中性外观（`base:outcrop_generic`）。
    Generic,
    /// 已知主矿，按矿床真实主矿显示。
    Main,
}

/// 按玩家图层决定矿床露头的外观；图层里没有该矿床或等级为 0 时都是通用露头。
pub fn outcrop_appearance(layer: &Layer, key: &SiteKey) -> Outcrop {
    match layer.get(key) {
        Some(e) if e.level >= 1 => Outcrop::Main,
        _ => Outcrop::Generic,
    }
}

/// 勘测镐挖下一块矿体：只处理矿床，知识等级至少为 1，已有更高等级和读数保持，
/// 并按 `Layer::on_mined` 的规则更新实测读数。返回挖后该矿床的等级；非矿床返回 `None`。
pub fn pick_mine(layer: &mut Layer, key: SiteKey, at_ms: u64) -> Option<u8> {
    if key.kind != SiteKind::Deposit {
        return None;
    }
    layer.on_mined(key, at_ms);
    layer.get(&key).map(|e| e.level)
}

/// 勘测台读入勘测卷后的合并结果摘要，供界面显示。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MergeReport {
    /// 卷上本来没有、读入后新出现在图层里的场地数。
    pub added: usize,
    /// 知识等级被抬高的已有场地数。
    pub raised: usize,
    /// 等级不变但读数被更新（更晚或同刻更少）的场地数。
    pub refreshed: usize,
}

/// 勘测台写卷：把图层在 `at_ms` 时刻的拷贝写成勘测卷字节。
pub fn table_write(layer: &Layer, at_ms: u64) -> Vec<u8> {
    layer.to_scroll(at_ms)
}

/// 勘测台读卷：按“较高等级、较晚读数”合并进图层，并返回合并摘要。
/// 卷无效时图层保持不变并返回原因；同一份卷读第二次摘要全为 0。
pub fn table_read(layer: &mut Layer, scroll: &[u8]) -> Result<MergeReport, &'static str> {
    let before = layer.clone();
    layer.read_scroll(scroll)?;
    let mut report = MergeReport::default();
    for (k, now) in &layer.entries {
        match before.get(k) {
            None => report.added += 1,
            Some(old) if now.level > old.level => report.raised += 1,
            Some(old) if old != now => report.refreshed += 1,
            Some(_) => {}
        }
    }
    Ok(report)
}

/// 同队信标：把全队图层互相合并，合并后每人的图层相同，且与成员顺序无关。
pub fn team_merge(layers: &mut [Layer]) {
    let mut all = Layer::default();
    for l in layers.iter() {
        all.merge(l);
    }
    for l in layers.iter_mut() {
        *l = all.clone();
    }
}

/// 勘测图上的一个标记。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Marker {
    /// 场地键（种类与方块坐标）。
    pub key: SiteKey,
    /// 玩家对该场地的知识等级。
    pub level: u8,
}

/// 随身勘测图：列出等级不低于 `min_level` 的标记，`kind` 为 `None` 时不限种类，
/// 按场地键升序排列，结果只取决于图层内容。
pub fn map_markers(layer: &Layer, kind: Option<SiteKind>, min_level: u8) -> Vec<Marker> {
    layer
        .entries
        .iter()
        .filter(|(k, e)| e.level >= min_level && kind.is_none_or(|w| k.kind == w))
        .map(|(&key, e)| Marker {
            key,
            level: e.level,
        })
        .collect()
}
