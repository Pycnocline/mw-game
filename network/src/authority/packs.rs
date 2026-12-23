//! 开服时核对世界与运行时两个来源的版本。选装状态独立保存，保留历史不会重新启用休眠包。

use super::service::AuthorityConfig;
use anyhow::{anyhow, ensure, Context, Result};
use mw_pack_host::{profile_packs, ACTIVE_KEY};
use mw_runtime::{
    resolve_packs, MissingPackPolicy, PackPlan, PackRequirements, SavedPacks, World,
    ENGINE_VERSION, SAVED_PACKS_RECORD_KEY,
};
use mw_save::{DirStore, StateStore, WorldMeta};

/// 客户端还装配不出来的玩法包：握手要求两边清单一致，开服按存档恢复时带上它就没人能进。
const CLIENT_UNSUPPORTED: [&str; 1] = ["claims"];

pub(super) struct PackInfo {
    pub requirements: PackRequirements,
    pub dormant: Vec<String>,
}

pub(super) struct Resolved {
    pub plan: PackPlan,
    pub history: SavedPacks,
    pub info: PackInfo,
    pub runtime_policy: MissingPackPolicy,
    has_runtime: bool,
}

fn read(meta: &WorldMeta, key: &str) -> Result<Option<SavedPacks>> {
    meta.records
        .get(key)
        .map(|raw| {
            SavedPacks::decode_text(raw)
                .map_err(|e| anyhow!("invalid saved packs record {key}: {e}"))
        })
        .transpose()
}

impl Resolved {
    pub(super) fn open(
        cfg: &AuthorityConfig,
        meta: &WorldMeta,
        store: &mut DirStore,
    ) -> Result<Self> {
        for key in [SAVED_PACKS_RECORD_KEY, ACTIVE_KEY] {
            ensure!(
                meta.records.get(key) == store.meta().records.get(key),
                "开服期间玩法包记录 {key} 发生变化，请重试"
            );
        }
        let runtime = mw_runtime::read_saved_packs(store)
            .map_err(|e| anyhow!("authority world load {e:?}"))?;
        let saved = read(meta, SAVED_PACKS_RECORD_KEY)?;
        let active = read(meta, ACTIVE_KEY)?;
        // 只有旧历史表时，无法区分之前的停用决定，按原表选择。显式空串要保留。
        let selected = active.as_ref().or(saved.as_ref()).or(runtime.as_ref());
        let manifest = cfg
            .packs
            .iter()
            .copied()
            .filter(|m| {
                !cfg.restore_packs || selected.is_some_and(|s| s.version_of(m.id).is_some())
            })
            .collect::<Vec<_>>();
        let mut plan = resolve_packs(ENGINE_VERSION, &manifest)
            .map_err(|e| anyhow!("invalid authority pack plan: {e:?}"))?;
        if cfg.restore_packs {
            if let Some(required) = selected {
                required
                    .verify_against(&plan, cfg.missing_pack_policy)
                    .map_err(|e| anyhow!("authority pack compatibility error: {e:?}"))?;
            }
            // 核对过版本再摘掉，存档里的记录留在历史里。
            plan.ordered.retain(|m| !CLIENT_UNSUPPORTED.contains(&m.id));
            validate_groups(&plan)?;
        }
        let mut history = SavedPacks::default();
        for previous in [saved.as_ref(), active.as_ref(), runtime.as_ref()]
            .into_iter()
            .flatten()
        {
            history = history.merge_history(previous);
        }
        // 自动模式只要求当前启用项。显式装配保留原有策略，Refuse 对全部历史生效。
        let runtime_policy = if cfg.restore_packs {
            MissingPackPolicy::KeepDormant
        } else {
            cfg.missing_pack_policy
        };
        let dormant = history
            .verify_against(&plan, runtime_policy)
            .map_err(|e| anyhow!("authority pack compatibility error: {e:?}"))?;
        let history = history.merge_with_plan(&plan);
        let requirements = PackRequirements::from_plan(ENGINE_VERSION, &plan);
        Ok(Self {
            plan,
            history,
            info: PackInfo {
                requirements,
                dormant,
            },
            runtime_policy,
            has_runtime: runtime.is_some(),
        })
    }

    pub(super) fn load(&self, world: &mut World, store: &mut dyn StateStore) -> Result<bool> {
        if self.has_runtime {
            world
                .load_with_policy(store, &self.plan, self.runtime_policy)
                .map_err(|e| anyhow!("authority world load {e:?}"))?;
        }
        Ok(self.has_runtime)
    }
}

// 桌面工厂是五个接线模块的组合，库网配方必须有该组合。不能发布客户端无法装配的半组。
fn validate_groups(plan: &PackPlan) -> Result<()> {
    let factory = [
        "blocks",
        "endgame",
        "fluidfield",
        "logistics",
        "machine",
        "magic",
        "power",
        "structure",
    ];
    let count = factory.iter().filter(|id| plan.contains(id)).count();
    ensure!(
        count == 0 || count == factory.len(),
        "服务端工厂玩法包清单不完整"
    );
    ensure!(
        !plan.contains("vault") || count == factory.len(),
        "库网玩法包 vault 需要工厂"
    );
    Ok(())
}

/// 由原有存档批次一起提交，禁止先单独切换元数据。
pub(super) fn save(store: &mut DirStore, world: &World, history: &SavedPacks) -> Result<()> {
    let plan = world.pack_plan().context("missing authority pack plan")?;
    let mut profile = super::pool::read_world_profile(store.meta())?;
    profile.packs = profile_packs(plan);
    let active = SavedPacks::from_plan(plan);
    store.update_meta(|meta| {
        meta.records.insert(ACTIVE_KEY.into(), active.encode_text());
        meta.records
            .insert(SAVED_PACKS_RECORD_KEY.into(), history.encode_text());
        meta.records
            .insert(mw_runtime::profile::RECORD_KEY.into(), profile.encode());
    })?;
    Ok(())
}
