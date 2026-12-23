//! 存档元数据解析、生成器版本校验与迁移时间戳辅助函数。

use crate::pocket::PLOT_PRESET;
use glam::DVec3;
use mw_runtime::profile::{WorldProfile, RECORD_KEY};
use mw_save::WorldMeta;
use mw_world::BlockPos;
use mw_worldgen::dimension::read_table;
use mw_worldgen::specialty::Override;
use mw_worldgen::versioning::{
    GeneratorCatalog, GeneratorPin, DEFAULT_PRESET, RECORD_GENERATOR_PRESET,
};
use mw_worldgen::{restore_world, Palette, Vista, WorldGen, FLAT_PRESET};

fn triple<T: std::str::FromStr>(text: &str) -> Option<[T; 3]> {
    let mut parts = text.split_whitespace();
    let xyz = [
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ];
    parts.next().is_none().then_some(xyz)
}

pub(super) fn parse_vec(text: &str) -> Option<DVec3> {
    let v = DVec3::from_array(triple(text)?);
    v.is_finite().then_some(v)
}

pub(super) fn parse_pos(text: &str) -> Option<BlockPos> {
    let [x, y, z] = triple(text)?;
    Some(BlockPos::new(x, y, z))
}

fn create_generator(
    version: u32,
    seed: i64,
    preset: &str,
    palette: Palette,
    overrides: Vec<Override>,
) -> Result<WorldGen, String> {
    match preset {
        DEFAULT_PRESET if version == 2 => {
            let mut gen = WorldGen::standard_v2(seed, palette);
            gen.apply_guarantee(overrides);
            Ok(gen)
        }
        DEFAULT_PRESET | mw_sites::FRONTIER_PRESET => Ok(restore_world(seed, palette, overrides)),
        FLAT_PRESET => Ok(WorldGen::flat(seed, palette)),
        mw_voyage::FAR_PRESET => mw_voyage::far_world(seed, palette),
        PLOT_PRESET => crate::pocket::plot_world(seed, palette),
        // 固定地图的方块在打开存档时由 `expedition::dress` 接上。
        #[cfg(feature = "factory")]
        crate::EXPEDITION_PRESET => Ok(WorldGen::flat(seed, palette)),
        _ => Vista::from_preset(preset)
            .map(|v| v.generator(seed, palette))
            .ok_or_else(|| format!("不支持的世界生成器预设：{preset}")),
    }
}

pub(super) fn generator_catalog(
    palette: Palette,
    overrides: Vec<Override>,
) -> GeneratorCatalog<WorldGen> {
    let mut catalog = GeneratorCatalog::new();
    for version in [1_u32, 2_u32] {
        let palette = palette.clone();
        let overrides = overrides.clone();
        catalog
            .register(version, move |seed, preset| {
                create_generator(version, seed, preset, palette.clone(), overrides.clone())
            })
            .expect("register built-in generator");
    }
    catalog
}

/// 站在这一格顶面正中时脚底的位置。
pub(crate) fn feet_on(x: f64, y: f64, z: f64) -> DVec3 {
    DVec3::new(x + 0.5, y + 1.0, z + 0.5)
}

/// 主维度的生成器钉选。旧档若只在世界配置里写了 `preset=`，且没有 `generator.preset`，按它读。
pub(super) fn main_pin(meta: &WorldMeta) -> Result<GeneratorPin, String> {
    let mut records = meta.records.clone();
    if !records.contains_key(RECORD_GENERATOR_PRESET) {
        let legacy = meta
            .records
            .get(RECORD_KEY)
            .and_then(|t| WorldProfile::decode_legacy(t).ok())
            .and_then(|(_, preset)| preset);
        if let Some(preset) = legacy {
            records.insert(RECORD_GENERATOR_PRESET.into(), preset);
        }
    }
    Ok(read_table(&records, meta.spawn)?.remove(0).pin)
}

/// 校验维度表里每个维度的钉选都能由当前目录创建。
pub(super) fn validate_world_pin(
    meta: &WorldMeta,
    catalog: &GeneratorCatalog<WorldGen>,
) -> Result<(), String> {
    main_pin(meta)?;
    for dim in read_table(&meta.records, meta.spawn)? {
        if !catalog.supports(dim.pin.version) {
            return Err(format!("不支持的世界生成器版本：{}", dim.pin.version));
        }
        let known = matches!(
            dim.pin.preset.as_str(),
            DEFAULT_PRESET
                | mw_sites::FRONTIER_PRESET
                | FLAT_PRESET
                | mw_voyage::FAR_PRESET
                | PLOT_PRESET
        ) || Vista::from_preset(&dim.pin.preset).is_some();
        #[cfg(feature = "factory")]
        let known = known || dim.pin.preset == crate::EXPEDITION_PRESET;
        if !known {
            return Err(format!("不支持的世界生成器预设：{}", dim.pin.preset));
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn meta(records: &[(&str, &str)]) -> WorldMeta {
        WorldMeta {
            records: records
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            ..WorldMeta::default()
        }
    }

    #[test]
    fn old_saves_read_as_main_dimension() {
        assert_eq!(main_pin(&meta(&[])).unwrap(), GeneratorPin::default());
        let legacy = meta(&[("profile", "base:stable sim=stable packs= preset=frontier")]);
        assert_eq!(main_pin(&legacy).unwrap().preset, "frontier");
        let both = meta(&[
            ("profile", "base:stable preset=frontier"),
            ("generator.preset", "standard"),
        ]);
        assert_eq!(main_pin(&both).unwrap().preset, "standard");
        let blank = meta(&[("profile", "base:stable preset=")]);
        assert_eq!(main_pin(&blank).unwrap().preset, DEFAULT_PRESET);
    }

    #[test]
    fn extra_dimension_pins_are_validated() {
        let palette = Palette::register(&mut mw_world::Registry::new()).unwrap();
        let catalog = generator_catalog(palette, Vec::new());
        assert!(catalog.supports(1));
        assert!(catalog.supports(2));
        assert!(!catalog.supports(9));
        assert!(catalog
            .create(&GeneratorPin::new(2, DEFAULT_PRESET).unwrap(), 42)
            .is_ok());
        assert!(validate_world_pin(&meta(&[]), &catalog).is_ok());
        let bad = meta(&[
            ("dimensions", "pack:deep"),
            ("dim.pack-deep.generator.version", "9"),
            ("dim.pack-deep.generator.preset", "standard"),
        ]);
        assert!(validate_world_pin(&bad, &catalog).is_err());
    }

    #[test]
    fn frontier_pin_is_accepted_and_builds_worldgen() {
        let palette = Palette::register(&mut mw_world::Registry::new()).unwrap();
        let catalog = generator_catalog(palette, Vec::new());
        let frontier_meta = meta(&[("generator.preset", mw_sites::FRONTIER_PRESET)]);
        assert!(validate_world_pin(&frontier_meta, &catalog).is_ok());
        let pin = main_pin(&frontier_meta).unwrap();
        assert_eq!(pin.preset, mw_sites::FRONTIER_PRESET);
        let gen = catalog.create(&pin, 2026).unwrap();
        assert!(!gen.stage_names().contains(&"sites"));
    }
}
