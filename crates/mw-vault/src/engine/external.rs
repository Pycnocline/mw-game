//! 加工卡接真实机器时的几个入口：产物只凭外部回执入账，撤单时处理还没做完的批次。

use super::{Engine, JobId, State};
use crate::card::Card;
use crate::job::{Flight, Job};
use crate::vault::Stock;

impl Engine {
    /// 打开后加工卡到时间不会自己产出，只等 [`Engine::receive`]；装配卡仍按时长完成。
    pub fn wait_for_machines(&mut self) {
        self.external = true;
    }

    /// 引擎当前的游戏时刻，读档后宿主从这里接着计时。
    pub fn now_ms(&self) -> u64 {
        self.now
    }

    /// 全部任务（含最近结束的），按编号升序。
    pub fn jobs(&self) -> impl Iterator<Item = &Job> {
        self.jobs.values()
    }

    /// 进行中和撤单后仍有批次在机器里的任务的在加工批次，按任务编号、批号升序。
    /// 卡是下单时冻结的那一份。
    pub fn flights(&self) -> impl Iterator<Item = (JobId, Flight, &Card)> {
        self.active.iter().flat_map(|(&id, exec)| {
            let job = &self.jobs[&id];
            job.flights
                .iter()
                .filter_map(move |f| Some((id, *f, exec.book.get(f.card)?)))
        })
    }

    /// 放弃一批。`refund` 为真时原料还没交给机器，原样退回公共存储；为假时原料已经在机器里，
    /// 或机器已被拆除，只结束这一批。只用于撤单后的任务，进行中的任务返回 `false`。
    pub fn abort(&mut self, job: JobId, batch: u64, refund: bool, vault: &mut dyn Stock) -> bool {
        let Some(j) = self.jobs.get_mut(&job) else {
            return false;
        };
        if j.state != State::Cancelled {
            return false;
        }
        let Some(i) = j.flights.iter().position(|f| f.batch == batch) else {
            return false;
        };
        let f = j.flights.remove(i);
        let Some(exec) = self.active.get_mut(&job) else {
            return false;
        };
        exec.receipts.retain(|r| r.batch != batch);
        let inputs = exec
            .book
            .get(f.card)
            .map(|c| c.inputs.clone())
            .unwrap_or_default();
        self.schedule.land(f.machine);
        if refund {
            for a in inputs {
                self.hand_to_vault(a.medium, a.key, a.qty, vault);
            }
        }
        self.finish(job, vault);
        self.issue_all();
        true
    }
}
