//! 开档时区分已启用玩法包与历史版本，持有同一把存档锁直至会话结束。

use crate::pack::PackConfig;
use crate::pack_manifest::{format_pack_error, pack_config_from_saved};
use crate::saving_meta::SaveNotice;
use mw_migrate::SaveLock;
use mw_pack_host::ACTIVE_KEY;
use mw_runtime::profile::{WorldProfile, RECORD_KEY};
use mw_runtime::{MissingPackPolicy, PackPlan, SavedPacks, SAVED_PACKS_RECORD_KEY};
use mw_save::WorldMeta;
use std::path::PathBuf;

/// 读取注册表所需的玩法包选择时就加锁，避免用另一代的内容开档。
pub(super) struct SavePath {
    pub dir: Option<PathBuf>,
    pub lock: Option<SaveLock>,
    history: SavedPacks,
    required: Option<SavedPacks>,
    policy: MissingPackPolicy,
}

impl SavePath {
    pub fn prepare(
        dir: Option<PathBuf>,
        selection: Option<(PackConfig, MissingPackPolicy)>,
    ) -> Result<(Self, PackConfig), String> {
        let mut lock = None;
        let mut active = None;
        let mut history = SavedPacks::default();
        if let Some(d) = &dir {
            if d.join("world.txt")
                .try_exists()
                .map_err(|e| e.to_string())?
            {
                lock = Some(SaveLock::acquire(d).map_err(|e| e.to_string())?);
                mw_migrate::recover(&mut mw_migrate::DirFs::new(d))
                    .map_err(|e| format!("恢复中断的存档升级失败：{e:?}"))?;
                let meta = mw_save::read_world_meta(d).map_err(|e| e.to_string())?;
                let decode = |key: &str| {
                    meta.records
                        .get(key)
                        .map(|raw| SavedPacks::decode_text(raw))
                        .transpose()
                        .map_err(|e| format!("存档里的玩法包记录 {key} 无法读取：{e}"))
                };
                let saved = decode(SAVED_PACKS_RECORD_KEY)?;
                active = decode(ACTIVE_KEY)?.or_else(|| saved.clone());
                history = saved.unwrap_or_default();
                if let Some(enabled) = &active {
                    history = history.merge_history(enabled);
                }
            }
        }
        // 自动重开须恢复全部上次启用的包；显式改选才允许按调用方策略休眠。
        let (packs, policy, required) = match selection {
            Some((packs, policy)) => (packs, policy, None),
            None => (
                active
                    .as_ref()
                    .map(pack_config_from_saved)
                    .unwrap_or_default(),
                MissingPackPolicy::KeepDormant,
                active,
            ),
        };
        Ok((
            Self {
                dir,
                lock,
                history,
                required,
                policy,
            },
            packs,
        ))
    }

    pub fn verify(&self, plan: &PackPlan) -> Result<(SavedPacks, Vec<SaveNotice>), String> {
        if let Some(active) = &self.required {
            active
                .verify_against(plan, MissingPackPolicy::Refuse)
                .map_err(|e| format_pack_error(&e))?;
            if active.len() != plan.len() {
                return Err("存档的启用清单不完整，无法按原组合恢复玩法包".into());
            }
        }
        let dormant = self
            .history
            .verify_against(plan, self.policy)
            .map_err(|e| format_pack_error(&e))?;
        let notices = dormant.into_iter().map(SaveNotice::DormantPack).collect();
        Ok((self.history.merge_with_plan(plan), notices))
    }
}

/// 活跃清单、历史版本与世界配置随同一次世界提交更新。
pub(super) struct PackSnapshot<'a> {
    pub history: &'a SavedPacks,
    pub plan: &'a PackPlan,
    pub profile: &'a WorldProfile,
}

impl PackSnapshot<'_> {
    pub fn write(self, meta: &mut WorldMeta) {
        let mut profile = self.profile.clone();
        profile.packs = mw_pack_host::profile_packs(self.plan);
        meta.records.insert(RECORD_KEY.into(), profile.encode());
        meta.records
            .insert(SAVED_PACKS_RECORD_KEY.into(), self.history.encode_text());
        meta.records.insert(
            ACTIVE_KEY.into(),
            SavedPacks::from_plan(self.plan).encode_text(),
        );
    }
}

/// 更新玩家位置、运动状态与可选玩法包记录，供同一次元数据提交写入。重生点由 `saving::respawn` 写入。
pub(super) fn update_player_meta(
    m: &mut WorldMeta,
    feet: glam::DVec3,
    motion: Option<&crate::player_motion::PlayerMotionSave>,
    packs: Option<PackSnapshot<'_>>,
) {
    m.records
        .insert("player".into(), format!("{} {} {}", feet.x, feet.y, feet.z));
    if let Some(motion) = motion {
        m.records.insert(
            crate::player_motion::PLAYER_MOTION_KEY.into(),
            motion.encode(),
        );
    }
    if let Some(saved) = packs {
        saved.write(m);
    }
}
