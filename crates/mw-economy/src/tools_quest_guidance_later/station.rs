//! 提交台与观察台：提交只收要求的东西，观察台不取走物品。

use super::{LaterEvent, LaterGoal, LaterTask, TaskBoard};

/// 一项提交要求：物品或液体的键与总量。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Need {
    /// 物品或液体标识。
    pub key: String,
    /// 总量。
    pub qty: u32,
}

/// 一次提交的结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Submit {
    /// 被收下的量。
    pub taken: u32,
    /// 退回的量：没要求的东西与超出的部分。
    pub returned: u32,
    /// 收下后是否到数，到数即自动勾选。
    pub complete: bool,
}

/// 提交台统一处理物品与液体：只收要求的键，收到总量为止，其余原样退回。
pub fn submit(need: &Need, have: u32, key: &str, qty: u32) -> Submit {
    let room = need.qty.saturating_sub(have);
    let taken = if key == need.key { qty.min(room) } else { 0 };
    Submit {
        taken,
        returned: qty - taken,
        complete: need.qty > 0 && have.saturating_add(taken) >= need.qty,
    }
}

impl TaskBoard {
    /// 向提交台交液体任务：收下的量记为进度事件，到数后任务自动勾选。
    /// 任务不存在、已完成或不是液体任务时全部退回。
    pub fn submit_fluid(
        &mut self,
        tasks: &[LaterTask],
        event_id: u64,
        player: u64,
        task_id: &str,
        fluid: &str,
        amount: u32,
    ) -> Submit {
        let task = tasks.iter().find(|t| t.id == task_id);
        let Some((
            task,
            LaterGoal::Fluid {
                fluid: f,
                amount: total,
            },
        )) = task
            .map(|t| (t, &t.goal))
            .filter(|(t, _)| !self.done.contains_key(&t.id))
        else {
            return Submit {
                taken: 0,
                returned: amount,
                complete: false,
            };
        };
        let need = Need {
            key: f.clone(),
            qty: *total,
        };
        let out = submit(&need, self.progress(&task.id), fluid, amount);
        if out.taken > 0 {
            let ev = LaterEvent::FluidSubmitted {
                fluid: f.clone(),
                amount: out.taken,
            };
            self.apply(tasks, event_id, player, &ev);
        }
        out
    }
}

/// 放在目标机器旁的观察台：机器首次工作后算作“观察”完成。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObserveStation {
    machine: String,
    seen: bool,
}

impl ObserveStation {
    /// 观察 `machine` 这种机器。
    pub fn new(machine: &str) -> Self {
        Self {
            machine: machine.to_owned(),
            seen: false,
        }
    }

    /// 旁边的机器工作了一次。只有目标机器的第一次返回 `true`，之后与别的机器都是 `false`。
    pub fn on_machine_work(&mut self, machine: &str) -> bool {
        let first = !self.seen && machine == self.machine;
        self.seen |= first;
        first
    }

    /// 观察台从不取走物品。
    pub fn takes_items(&self) -> bool {
        false
    }
}
