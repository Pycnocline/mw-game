//! 个人重生点和床绑定跟随世界元数据提交。旧桌面体征文件只用于补缺。

use crate::life::bed_feet;
use crate::player_record::RecordSource;
use crate::saving_meta::{parse_pos, parse_vec, SaveNotice};
use glam::DVec3;
use mw_save::WorldMeta;
use mw_world::BlockPos;
use std::path::Path;

const POINT: &str = "respawn";
const BED: &str = "respawn_bed";
const CLEARED: &str = "none";

/// 显式写入清除标记，区分“从未导入”和“已经清除”，防止旧侧车恢复已拆的床。
pub(super) fn write(meta: &mut WorldMeta, point: Option<DVec3>, bed: Option<BlockPos>) {
    let text = point.map_or_else(
        || CLEARED.to_owned(),
        |p| format!("{} {} {}", p.x, p.y, p.z),
    );
    meta.records.insert(POINT.into(), text);
    if let Some(b) = bed.filter(|&b| point == Some(bed_feet(b))) {
        meta.records
            .insert(BED.into(), format!("{} {} {}", b.x, b.y, b.z));
    } else {
        meta.records.remove(BED);
    }
}

pub(super) fn read(
    meta: &WorldMeta,
    dir: &Path,
    source: &RecordSource,
    notices: &mut Vec<SaveNotice>,
) -> (Option<DVec3>, Option<BlockPos>) {
    // 玩家记录进了状态域后，旧体征文件只是备份，不再参与重生点补缺。
    let text = if *source != RecordSource::Domain {
        std::fs::read_to_string(dir.join("vitals.txt")).unwrap_or_default()
    } else {
        String::new()
    };
    let legacy = text.lines().next().and_then(|line| {
        let (key, value) = line.trim().split_once(char::is_whitespace)?;
        (key == POINT).then_some(value.trim())
    });
    resolve(meta, legacy, notices)
}

fn resolve(
    meta: &WorldMeta,
    legacy: Option<&str>,
    notices: &mut Vec<SaveNotice>,
) -> (Option<DVec3>, Option<BlockPos>) {
    let old = legacy.and_then(parse_vec);
    let Some(record) = meta.records.get(POINT) else {
        // 旧首行没有床坐标，不能拿孤立的床记录给它补绑定。
        return (old, None);
    };
    let point = parse_vec(record);
    if point.is_none() && record != CLEARED {
        notices.push(SaveNotice::ReadProblem(format!(
            "records.{POINT} = {record:?}"
        )));
        return (old, None);
    }
    if let Some(value) = legacy.filter(|_| old != point) {
        notices.push(SaveNotice::ReadProblem(format!(
            "records.{POINT} = {record:?} != vitals.txt: {POINT} {value:?}"
        )));
    }
    let bed = meta
        .records
        .get(BED)
        .and_then(|s| parse_pos(s))
        .filter(|&b| point == Some(bed_feet(b)));
    (point, bed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_coordinates_and_unrelated_beds_do_not_bind() {
        let mut meta = WorldMeta::default();
        let mut notices = Vec::new();
        for value in ["none", "NaN 2 3", "1 inf 3", "1 2 x 3", "1 2", "1 2 3 4"] {
            assert_eq!(resolve(&meta, Some(value), &mut notices), (None, None));
        }
        meta.records.insert(BED.into(), "1 2 3".into());
        meta.records.insert(POINT.into(), "NaN 3 3.5".into());
        let old = Some(DVec3::new(1.5, 3.0, 3.5));
        assert_eq!(resolve(&meta, Some("1.5 3 3.5"), &mut notices), (old, None));
        assert!(!notices.is_empty());
        meta.records.insert(POINT.into(), "4 5 6".into());
        assert_eq!(
            resolve(&meta, None, &mut notices),
            (Some(DVec3::new(4., 5., 6.)), None)
        );
    }
}
