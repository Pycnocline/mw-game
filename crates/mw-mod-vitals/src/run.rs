//! 操作的纯计算：同一函数服务核对与应用，不读时钟。

use crate::{Death, Op, Outcome, VitalsRec};
use mw_runtime::Reject;
use mw_vitals::VitalsConfig;

/// 时间推进的固定步长，毫秒，等于 20 Hz 的一个游戏刻。
pub const STEP_MS: u32 = 50;

/// 单次 [`Op::Tick`] 的毫秒上限，防止一条意图占用过多算力。
pub const MAX_TICK_MS: u32 = 60_000;

/// 在 `rec` 上执行 `op`，返回结果。拒绝时 `rec` 不变。
pub(crate) fn run(
    cfg: &VitalsConfig,
    player: u64,
    rec: &mut VitalsRec,
    op: &Op,
) -> Result<Outcome, Reject> {
    let mut v = rec.vitals(cfg);
    let mut out = Outcome::default();
    let mut carry = rec.carry_ms;
    let mut relic_done = rec.relic_done;
    match *op {
        Op::Damage { amount, cause } => {
            if amount == 0 {
                return Err(Reject::Invalid("伤害点数为 0"));
            }
            out.hits.extend(v.apply_damage(cause, amount));
        }
        Op::Heal { amount } => {
            if amount == 0 {
                return Err(Reject::Invalid("回复点数为 0"));
            }
            v.heal(amount);
        }
        Op::Tick { dt_ms, env } => {
            if dt_ms > MAX_TICK_MS {
                return Err(Reject::Invalid("单次推进超过上限"));
            }
            // 死亡后时间不再流逝；残余同样不累积。
            if !v.is_dead() {
                let total = carry + dt_ms;
                carry = total % STEP_MS;
                for _ in 0..total / STEP_MS {
                    let (hits, healed) = v.tick_with_heal(&env, STEP_MS);
                    out.hits.extend(hits);
                    out.healed = out.healed.saturating_add(healed);
                }
            }
        }
        Op::Respawn => {
            if !v.is_dead() {
                return Err(Reject::Invalid("玩家未死亡"));
            }
            v.respawn();
            carry = 0;
            relic_done = false;
        }
        Op::SetCreative(on) => v.set_invulnerable(on),
        Op::MarkRelic { seq } => {
            if !v.is_dead() || seq != rec.death_seq || rec.relic_done {
                return Err(Reject::Invalid("不是待处理的死亡序号"));
            }
            relic_done = true;
        }
    }
    let mut death_seq = rec.death_seq;
    if let Some(hit) = out.hits.iter().find(|h| h.died) {
        death_seq += 1;
        relic_done = false;
        out.death = Some(Death {
            player,
            seq: death_seq,
            source: hit.source,
        });
    }
    *rec = VitalsRec::from_vitals(&v, carry, death_seq, relic_done);
    Ok(out)
}
