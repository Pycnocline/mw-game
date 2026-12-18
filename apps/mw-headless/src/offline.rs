//! 按明确的游戏时刻追帧，不读取墙钟。存档中的世界时钟就是下次继续的位置。
use mw_mod_machine::{MachineSnapshot, MACHINE_ID};
use mw_mod_settle::{catch_up_world, Policy, RuntimeSteady, SettleSnapshot, SETTLE_ID};
use mw_runtime::World;

pub(super) fn run(world: &mut World, to: u64, budget: u32) -> Result<(), String> {
    let (_, ledger) = world
        .snapshot_of::<SettleSnapshot>(SETTLE_ID)
        .ok_or("离线追帧需要启用 base:settle")?;
    let policy = Policy {
        max_settle_ms: ledger.max_settle_ms,
    };
    // 单世界运行器用 0 号基地的 touch 命令明示休眠起点。未登记时从本次离线前开始。
    let since = ledger
        .bases
        .iter()
        .find(|b| b.base == 0)
        .map_or(world.now_ms(), |b| b.last_active_ms);
    let result = catch_up_world(world, policy, since, to, budget, RuntimeSteady)
        .map_err(|e| format!("离线追帧失败，{e:?}"))?;
    let p = result.progress;
    println!(
        "offline reached_ms={} done={} steps={} jumps={} events={} dormant={}",
        p.reached_ms,
        p.done,
        p.steps,
        result.steady_jumps,
        u64::from(p.steps) - result.steady_jumps,
        result.dormant && p.done,
    );
    if let Some((_, snap)) = world.snapshot_of::<MachineSnapshot>(MACHINE_ID) {
        for m in &snap.machines {
            println!(
                "machine input={} output={} running={} progress_ms={:?} eta_ms={:?} energy={}",
                m.input_total,
                m.output_total,
                m.running_batches,
                m.progress_ms,
                m.eta_ms,
                m.energy_used,
            );
        }
    }
    Ok(())
}
