//! 存档元数据中 `SavedPacks` 的读取、兼容性校验与休眠包告警生成。

use crate::pack_manifest::format_pack_error;
use crate::saving_meta::SaveNotice;
use mw_runtime::{MissingPackPolicy, PackPlan, SavedPacks, SAVED_PACKS_RECORD_KEY};
use mw_save::WorldMeta;

/// 核对存档记录中的玩法包清单；旧档缺少记录时安全恢复并补齐当前计划。
pub(super) fn verify_saved_packs(
    meta: &WorldMeta,
    plan: &PackPlan,
    policy: MissingPackPolicy,
) -> Result<(SavedPacks, Vec<SaveNotice>), String> {
    let Some(raw) = meta.records.get(SAVED_PACKS_RECORD_KEY) else {
        return Ok((SavedPacks::from_plan(plan), Vec::new()));
    };
    let saved =
        SavedPacks::decode_text(raw).map_err(|e| format!("存档里的玩法包记录无法读取：{e}"))?;
    let dormant = saved
        .verify_against(plan, policy)
        .map_err(|e| format_pack_error(&e))?;
    let notices = dormant.into_iter().map(SaveNotice::DormantPack).collect();
    Ok((saved.merge_with_plan(plan), notices))
}

/// 将 `SavedPacks` 编码并写入世界元数据记录表。
pub(super) fn write_saved_packs(meta: &mut WorldMeta, saved: &SavedPacks) {
    meta.records
        .insert(SAVED_PACKS_RECORD_KEY.into(), saved.encode_text());
}

/// 更新玩家位置、重生点与可选玩法包记录，供同一次元数据提交写入。
pub(super) fn update_player_meta(
    m: &mut WorldMeta,
    feet: glam::Vec3,
    respawn: Option<glam::Vec3>,
    respawn_bed: Option<mw_world::BlockPos>,
    packs: Option<&SavedPacks>,
) {
    m.records
        .insert("player".into(), format!("{} {} {}", feet.x, feet.y, feet.z));
    let set = |m: &mut WorldMeta, k: &str, v: Option<String>| match v {
        Some(val) => {
            m.records.insert(k.into(), val);
        }
        None => {
            m.records.remove(k);
        }
    };
    set(
        m,
        "respawn",
        respawn.map(|p| format!("{} {} {}", p.x, p.y, p.z)),
    );
    set(
        m,
        "respawn_bed",
        respawn_bed.map(|b| format!("{} {} {}", b.x, b.y, b.z)),
    );
    if let Some(saved) = packs {
        write_saved_packs(m, saved);
    }
}
