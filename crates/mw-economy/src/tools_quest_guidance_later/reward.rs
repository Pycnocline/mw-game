//! 奖励类型、队伍共享、一键领取与进度恢复。

use super::{LaterTask, TaskBoard};
use crate::Reward;

/// 奖励：既有奖励，或后期新增的任选一与配方解锁。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaterReward {
    /// 沿用既有奖励（工分、物品、奖励袋）。
    Plain(Reward),
    /// 多项里选一项，每项是一组（物品，数量）。
    Choice(Vec<Vec<(String, u32)>>),
    /// 解锁一条配方。
    Unlock(String),
}

/// 队伍成员完成同一任务时的发放方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareMode {
    /// 默认：全队只发放一次。
    Once,
    /// 选项里可改：每人一份。
    PerMember,
}

/// 实际发放的内容。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Payout {
    /// 既有奖励。
    Plain(Reward),
    /// 任选一里选中的那一项。
    Items(Vec<(String, u32)>),
    /// 解锁的配方标识。
    Unlock(String),
}

/// 领取失败的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaterClaimError {
    /// 任务不存在或团队尚未完成。
    NotDone,
    /// 这份奖励已领取过。
    AlreadyClaimed,
    /// 任选一奖励还没选。
    NeedChoice,
    /// 选的序号不在选项里。
    BadChoice,
}

/// 一键领取的结果。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ClaimAll {
    /// 已发放的（任务标识，内容），按任务顺序。
    pub paid: Vec<(String, Payout)>,
    /// 含任选一奖励、需先弹出选择的任务标识。
    pub needs_choice: Vec<String>,
}

fn claim_key(task: &LaterTask, player: u64) -> (String, u64) {
    let who = match task.share {
        ShareMode::Once => 0,
        ShareMode::PerMember => player,
    };
    (task.id.clone(), who)
}

impl TaskBoard {
    /// 这名玩家的奖励是否已领取：全队一份时看全队，每人一份时看本人。
    pub fn is_claimed(&self, task: &LaterTask, player: u64) -> bool {
        self.claimed.contains(&claim_key(task, player))
    }

    /// 领取一个已完成任务的奖励；任选一奖励必须给出选项序号。失败不改变账本。
    pub fn claim(
        &mut self,
        tasks: &[LaterTask],
        id: &str,
        player: u64,
        choice: Option<usize>,
    ) -> Result<Payout, LaterClaimError> {
        let task = tasks
            .iter()
            .find(|t| t.id == id)
            .filter(|t| self.done.contains_key(&t.id))
            .ok_or(LaterClaimError::NotDone)?;
        if self.is_claimed(task, player) {
            return Err(LaterClaimError::AlreadyClaimed);
        }
        let payout = match &task.reward {
            LaterReward::Plain(r) => Payout::Plain(r.clone()),
            LaterReward::Unlock(recipe) => Payout::Unlock(recipe.clone()),
            LaterReward::Choice(options) => {
                let i = choice.ok_or(LaterClaimError::NeedChoice)?;
                Payout::Items(options.get(i).ok_or(LaterClaimError::BadChoice)?.clone())
            }
        };
        self.claimed.insert(claim_key(task, player));
        Ok(payout)
    }

    /// 一次领取全部已完成任务的奖励；含任选一奖励的任务不领，列入 `needs_choice` 先选。
    pub fn claim_all(&mut self, tasks: &[LaterTask], player: u64) -> ClaimAll {
        let mut out = ClaimAll::default();
        for t in tasks {
            match self.claim(tasks, &t.id, player, None) {
                Ok(p) => out.paid.push((t.id.clone(), p)),
                Err(LaterClaimError::NeedChoice) => out.needs_choice.push(t.id.clone()),
                Err(_) => {}
            }
        }
        out
    }

    /// 自己的存档读不出时，从队友账本恢复已完成项；同一任务取靠前的队友。
    /// 恢复出的任务对 `player` 记为奖励已领取，不会再发一次。
    pub fn recover(tasks: &[LaterTask], player: u64, mates: &[&TaskBoard]) -> TaskBoard {
        let mut board = TaskBoard::default();
        for m in mates {
            for (id, by) in &m.done {
                if board.done.contains_key(id) || !tasks.iter().any(|t| &t.id == id) {
                    continue;
                }
                board.done.insert(id.clone(), *by);
                board.progress.insert(id.clone(), m.progress(id));
            }
        }
        for t in tasks.iter().filter(|t| board.done.contains_key(&t.id)) {
            board.claimed.insert(claim_key(t, player));
        }
        board
    }
}
