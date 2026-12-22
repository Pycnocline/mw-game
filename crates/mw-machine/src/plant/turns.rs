//! 缺电时的先后与轮流开工。没有机器在等、也没人改过档位时，申请顺序与按行
//! 排列完全相同，也不额外排序。
use super::{read_lock, Plant, Request};
use crate::turn::{PowerClass, Turn};
use mw_power::{LoadReq, Wait};
use std::cmp::Reverse;

pub(super) struct Starter {
    pub row: usize,
    pub count: u64,
    /// 单批的申请，编号在排好队后再填。
    pub load: LoadReq,
}

impl Plant {
    /// 开启分档与轮流开工。宿主建厂时设定，不进存档。
    /// 在线排产照常分页推进；连续窗口与整段并行不记队伍，开启后不使用。
    pub fn set_fair_turns(&mut self, on: bool) {
        if self.fair_turns != on {
            self.close_resident();
            self.live.invalidate();
            self.parallel.invalidate();
            self.fair_turns = on;
        }
    }

    /// 按行取各机器的队伍信息。
    pub(super) fn turns(&self) -> Vec<Turn> {
        self.machines
            .values()
            .map(|cell| read_lock(cell).turn)
            .collect()
    }
}

impl Starter {
    /// 把这台机器要开的每一批依次记进申请表。
    pub(super) fn push(&self, loads: &mut Vec<LoadReq>, keys: &mut Vec<Request>) {
        for _ in 0..self.count {
            loads.push(LoadReq {
                id: loads.len(),
                ..self.load
            });
            keys.push(Request::Start(self.row));
        }
    }
}

/// 在制批次按档位重排，同档保持原序。
pub(super) fn rank_running(loads: &mut [LoadReq], keys: &mut [Request], turns: &[Turn]) {
    if turns.iter().all(|t| t.class == PowerClass::Normal) {
        return;
    }
    let mut pairs: Vec<_> = loads.iter().copied().zip(keys.iter().copied()).collect();
    pairs.sort_by_key(|(_, key)| key.row().map(|row| turns[row].class));
    for (i, (load, key)) in pairs.into_iter().enumerate() {
        loads[i] = LoadReq { id: i, ..load };
        keys[i] = key;
    }
}

/// 待开工的机器按（档位，已等时长从长到短，行）排队。
pub(super) fn rank_starters(starters: &mut [Starter], turns: &[Turn]) {
    starters.sort_by_key(|s| {
        let turn = turns[s.row];
        (turn.class, Reverse(turn.waited_ms.unwrap_or(0)), s.row)
    });
}

/// 本轮结束后这台机器记下的已等时长。开上了一部分就排回队尾。
pub(super) fn next_turn(short: bool, started: Option<u64>, turn: Turn) -> Option<u64> {
    if !short {
        return None;
    }
    match started {
        Some(0) => turn.waited_ms.or(Some(0)),
        _ => Some(0),
    }
}

/// 供电侧的不足才排队；端口太小之类等不来。
pub(super) fn shortage(wait: Wait) -> bool {
    // 别处的电网还有电时，本网供不上报的是 NoPath。
    matches!(wait, Wait::SourceShort | Wait::Link(_) | Wait::NoPath)
}
