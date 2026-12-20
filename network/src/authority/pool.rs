//! 实时权威服务的世界配置读取、线程预算换算与模拟线程池创建。

use anyhow::{anyhow, Result};
use mw_runtime::profile::{WorldProfile, RECORD_KEY};
use mw_runtime::{ModuleSet, SimPool, ThreadBudget, ThreadMode, WorldWorkers};
use mw_save::WorldMeta;

/// 从存档元数据读取世界配置；缺少记录时按稳定世界处理。
pub(super) fn read_world_profile(meta: &WorldMeta) -> Result<WorldProfile> {
    match meta.records.get(RECORD_KEY) {
        Some(text) => {
            WorldProfile::decode(text).map_err(|e| anyhow!("invalid world profile record: {e}"))
        }
        None => Ok(WorldProfile::stable()),
    }
}

/// 按世界配置与可选线程模式换算有效预算，并在 `Test && sim > 1` 时创建模拟线程池。
pub(super) fn resolve_pool(
    profile: &WorldProfile,
    mode: Option<ThreadMode>,
) -> Result<(ThreadBudget, Option<SimPool>)> {
    let requested = match mode {
        Some(mode) => mode.resolve(std::thread::available_parallelism().map_or(1, usize::from)),
        None => ThreadBudget {
            sim: 1,
            chunks: 1,
            reserved: 1,
        },
    };
    let workers = WorldWorkers::new(profile, requested).map_err(|e| anyhow!("sim pool: {e}"))?;
    Ok((workers.budget(), workers.pool().cloned()))
}

/// 解析存档配置并按需挂载模拟线程池；返回 `(生效预算, WorldConfig.threads)`。
pub(super) fn prepare_world(
    set: &mut ModuleSet,
    meta: &WorldMeta,
    mode: Option<ThreadMode>,
) -> Result<(ThreadBudget, usize)> {
    let profile = read_world_profile(meta)?;
    let (budget, pool) = resolve_pool(&profile, mode)?;
    let world_threads = match pool {
        Some(pool) => {
            let n = pool.threads();
            set.sim_pool(pool);
            n
        }
        None => 1,
    };
    Ok((budget, world_threads))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn none_mode_stays_single_threaded_without_pool() {
        let (b, pool) = resolve_pool(&WorldProfile::test(), None).unwrap();
        assert_eq!((b.sim, b.chunks, b.reserved), (1, 1, 1));
        assert!(pool.is_none());
    }

    #[test]
    fn stable_profile_clamps_sim_to_one_and_skips_pool() {
        let mode = Some(ThreadMode::Manual { sim: 4, chunks: 3 });
        let (b, pool) = resolve_pool(&WorldProfile::stable(), mode).unwrap();
        assert_eq!((b.sim, b.chunks), (1, 3));
        assert!(pool.is_none());
    }

    #[test]
    fn test_profile_builds_sim_pool_when_sim_gt_one() {
        let mode = Some(ThreadMode::Manual { sim: 2, chunks: 3 });
        let (b, pool) = resolve_pool(&WorldProfile::test(), mode).unwrap();
        assert_eq!((b.sim, b.chunks), (2, 3));
        assert_eq!(pool.as_ref().map(SimPool::threads), Some(2));
    }

    #[test]
    fn missing_profile_record_defaults_to_stable() {
        let meta = WorldMeta::default();
        assert_eq!(read_world_profile(&meta).unwrap(), WorldProfile::stable());
    }

    #[test]
    fn test_profile_record_round_trips() {
        let mut meta = WorldMeta::default();
        let expected = WorldProfile::test();
        meta.records.insert(RECORD_KEY.into(), expected.encode());
        assert_eq!(read_world_profile(&meta).unwrap(), expected);
    }

    #[test]
    fn saved_profile_selects_effective_budget_before_build() {
        let mut meta = WorldMeta::default();
        for sim in [1, 2, 4, 8] {
            for profile in [WorldProfile::stable(), WorldProfile::test()] {
                meta.records.insert(RECORD_KEY.into(), profile.encode());
                let mut set = ModuleSet::new();
                let mode = Some(ThreadMode::Manual { sim, chunks: 2 });
                let (budget, threads) = prepare_world(&mut set, &meta, mode).unwrap();
                let expected = if profile.sim.sharded() { sim } else { 1 };
                assert_eq!(
                    (budget.sim, budget.chunks, threads),
                    (expected, 2, expected)
                );
                set.build(mw_runtime::WorldConfig {
                    threads,
                    ..Default::default()
                })
                .unwrap();
            }
        }
        meta.records
            .insert(RECORD_KEY.into(), "base:x sim=unknown".into());
        assert!(prepare_world(&mut ModuleSet::new(), &meta, None).is_err());
    }
}
