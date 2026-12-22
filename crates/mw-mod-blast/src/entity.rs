//! 冲击波对实体的伤害与推力。
//!
//! 宿主每轮先推进（一次或几次），再对每个实体调用一次 [`BlastState::expose`]，
//! 最后 [`BlastState::close_round`]。伤害只取决于波到达时的强度，与一轮多长无关。

use crate::wave::Wave;
use crate::{BlastState, Pos};

/// 这么强的波才伤人，更弱的只是一阵风。
const HARMLESS: u16 = 10;
/// 每多少强度算一点伤害：单个炸药旁边足以致命，八格外无伤。
const FORCE_PER_DAMAGE: u16 = 3;

/// 挨过强度 `force` 的波总共该受的伤害。
fn damage(force: u16) -> u32 {
    u32::from(force.saturating_sub(HARMLESS) / FORCE_PER_DAMAGE)
}

/// 一个实体对冲击波的感受进度，由宿主替每个实体保管，不必存档。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Exposure {
    wave: u64,
    felt: u16,
}

/// 实体在一轮里挨到的一下。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    /// 比此前最重的一下多出来的强度，几片波相加。
    pub force: u16,
    /// 该扣的伤害点数，0 表示只被推了一下。
    pub damage: u32,
    /// 被推开的方向：从强处指向弱处，未归一化，取最重的那片波。
    pub push: [i32; 3],
}

impl BlastState {
    /// 实体在 `pos` 这一轮挨了多重的一下。每轮推进后对每个实体调用一次。
    ///
    /// 只算这一轮新到达的波，事后走进弹坑不会受伤；同一片波里更强的后续只补差额，
    /// 不会把每一小步都算成一次完整伤害。
    pub fn expose(&self, entity: &mut Exposure, pos: Pos) -> Option<Hit> {
        let hits = self.faded.iter().chain(&self.wave);
        let mut all: Option<(u16, Hit)> = None;
        for hit in hits.filter_map(|wave| wave.strike(entity, pos)) {
            all = Some(match all {
                None => (hit.force, hit),
                Some((top, sum)) => {
                    let push = if hit.force > top { hit.push } else { sum.push };
                    let total = Hit {
                        force: sum.force.saturating_add(hit.force),
                        damage: sum.damage + hit.damage,
                        push,
                    };
                    (top.max(hit.force), total)
                }
            });
        }
        all.map(|(_, hit)| hit)
    }

    /// 这一轮的实体都结算完了：到此为止的到达不再伤人。
    pub fn close_round(&mut self) {
        self.faded.clear();
        if let Some(wave) = &mut self.wave {
            wave.fresh_from = wave.age.saturating_add(1);
        }
    }
}

impl Wave {
    fn strike(&self, entity: &mut Exposure, pos: Pos) -> Option<Hit> {
        let arrival = self.felt(pos);
        let fresh = arrival.filter(|&(_, when)| when >= self.fresh_from);
        if entity.wave != self.id {
            // 半途才认识这个实体（刚读档、刚出现）：先前到达的已经算过。
            let before = arrival.filter(|_| fresh.is_none());
            *entity = Exposure {
                wave: self.id,
                felt: before.map_or(0, |(best, _)| best),
            };
        }
        let (best, _) = fresh.filter(|&(best, _)| best > entity.felt)?;
        let felt = std::mem::replace(&mut entity.felt, best);
        let level = |d: [i32; 3]| {
            let p = [pos[0] + d[0], pos[1] + d[1], pos[2] + d[2]];
            self.felt(p).map_or(0, |f| i32::from(f.0))
        };
        let push = [
            level([-1, 0, 0]) - level([1, 0, 0]),
            level([0, -1, 0]) - level([0, 1, 0]),
            level([0, 0, -1]) - level([0, 0, 1]),
        ];
        Some(Hit {
            force: best - felt,
            damage: damage(best) - damage(felt),
            push,
        })
    }
}
