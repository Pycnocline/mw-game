//! 实时权威服务的世界配置读取、线程预算换算与模拟线程池创建。

use anyhow::{anyhow, Result};
use mw_runtime::profile::{WorldProfile, RECORD_KEY};
use mw_runtime::{ModuleSet, SimPool, ThreadBudget, ThreadMode};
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
    let Some(mode) = mode else {
        return Ok((
            ThreadBudget {
                sim: 1,
                chunks: 1,
                reserved: 1,
            },
            None,
        ));
    };
    let available = std::thread::available_parallelism().map_or(1, usize::from);
    let mut budget = mode.resolve(available);
    budget.chunks = budget.chunks.max(1);
    budget.reserved = budget.reserved.max(1);
    if !profile.sim.sharded() {
        budget.sim = 1;
        return Ok((budget, None));
    }
    budget.sim = budget.sim.max(1);
    if budget.sim > 1 {
        let pool = SimPool::for_budget(budget).map_err(|e| anyhow!("sim pool: {e}"))?;
        Ok((budget, Some(pool)))
    } else {
        Ok((budget, None))
    }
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
}
