//! 存档元数据解析、生成器版本校验与迁移时间戳辅助函数。

use glam::Vec3;
use mw_save::WorldMeta;
use mw_world::BlockPos;
use mw_worldgen::specialty::Override;
use mw_worldgen::versioning::{read_pin, GeneratorCatalog, DEFAULT_PRESET};
use mw_worldgen::{restore_world, Palette, WorldGen};

fn triple<T: std::str::FromStr>(text: &str) -> Option<[T; 3]> {
    let mut parts = text.split_whitespace();
    let xyz = [
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ];
    parts.next().is_none().then_some(xyz)
}

pub(super) fn parse_vec(text: &str) -> Option<Vec3> {
    let v = Vec3::from_array(triple(text)?);
    v.is_finite().then_some(v)
}

pub(super) fn parse_pos(text: &str) -> Option<BlockPos> {
    let [x, y, z] = triple(text)?;
    Some(BlockPos::new(x, y, z))
}

pub(super) fn generator_catalog(
    palette: Palette,
    overrides: Vec<Override>,
) -> GeneratorCatalog<WorldGen> {
    let mut catalog = GeneratorCatalog::new();
    catalog
        .register(1, move |seed, preset| {
            if preset != DEFAULT_PRESET {
                return Err(format!("不支持的世界生成器预设：{preset}"));
            }
            Ok(restore_world(seed, palette.clone(), overrides.clone()))
        })
        .expect("register v1 generator");
    catalog
}

pub(super) fn validate_world_pin(
    meta: &WorldMeta,
    catalog: &GeneratorCatalog<WorldGen>,
) -> Result<(), String> {
    let pin = read_pin(&meta.records)?;
    if !catalog.supports(pin.version) {
        return Err(format!("不支持的世界生成器版本：{}", pin.version));
    }
    if pin.preset != DEFAULT_PRESET {
        return Err(format!("不支持的世界生成器预设：{}", pin.preset));
    }
    Ok(())
}

pub(super) fn migrate_stamp() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_secs().max(1))
}

/// 存档层只上报事件和原始参数，由界面按当前语言生成提示。
#[derive(Debug)]
pub enum SaveNotice {
    /// 升级完成，可能附带备份路径。
    Migrated(Option<String>),
    /// 升级已回滚，附带失败原因。
    RolledBack(String),
    /// 迁移期间隔离的文件名。
    Quarantined(String),
    /// 清理旧备份失败。
    CleanupFailed(String),
    /// 当前未注册、按空气读取的方块名。
    MissingBlock(String),
    /// 存储上报的读档问题，未必都已隔离。
    ReadProblem(String),
    /// 卸载区块时写盘失败，保留原始存储错误。
    EvictionFailed(mw_save::SaveError),
    /// 会话自己触发的自动存档失败。
    AutosaveFailed(String),
    /// 存档记录了当前未启用的玩法包，数据已原样保留。
    DormantPack(String),
}

pub(super) fn migrate_report_notices(report: &mw_migrate::Report) -> Vec<SaveNotice> {
    let mut notices = Vec::new();
    match &report.outcome {
        mw_migrate::Outcome::Migrated => {
            notices.push(SaveNotice::Migrated(report.backup.clone()));
        }
        mw_migrate::Outcome::RolledBack(reason) => {
            notices.push(SaveNotice::RolledBack(reason.clone()));
        }
        mw_migrate::Outcome::NoOp | mw_migrate::Outcome::Refused(_) => {}
    }
    notices.extend(
        report
            .quarantined
            .iter()
            .cloned()
            .map(SaveNotice::Quarantined),
    );
    if let Some(warn) = &report.cleanup_warning {
        notices.push(SaveNotice::CleanupFailed(warn.clone()));
    }
    notices
}
