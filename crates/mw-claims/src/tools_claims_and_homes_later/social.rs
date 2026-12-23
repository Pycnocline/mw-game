//! 队伍与领地相关的界面数据：队伍聊天、挂机标记、进入提示、圈地界面与队伍面板。

use crate::{Col, PlayerId, Registry, TeamId};
use mw_world::{BlockPos, Coord};
use std::collections::{BTreeMap, BTreeSet};

/// 队伍频道里一行消息的来源。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChatKind {
    /// 成员发言。
    Member(PlayerId),
    /// 系统消息。
    System,
    /// 成员分享的路标。
    Waypoint {
        /// 分享者。
        by: PlayerId,
        /// 路标位置。
        at: [Coord; 3],
    },
}

/// 一行消息。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatLine {
    /// 发出时的游戏时间（毫秒）。
    pub at_ms: u64,
    /// 来源。
    pub kind: ChatKind,
    /// 文字，路标分享为空。
    pub text: String,
}

/// 队伍聊天错误。
#[derive(Debug, PartialEq, Eq)]
pub enum ChatError {
    /// 发言者不在任何队伍。
    NotInTeam,
}

/// 各队伍独立的聊天频道。
#[derive(Default, Debug)]
pub struct TeamChat(BTreeMap<TeamId, Vec<ChatLine>>);

impl TeamChat {
    /// 空频道集合。
    pub fn new() -> Self {
        Self::default()
    }

    fn push(&mut self, t: TeamId, line: ChatLine) {
        self.0.entry(t).or_default().push(line);
    }

    /// 成员发言，只进入自己队伍的频道。
    pub fn say(
        &mut self,
        reg: &Registry,
        from: PlayerId,
        text: &str,
        at_ms: u64,
    ) -> Result<(), ChatError> {
        let t = reg.team_of(from).ok_or(ChatError::NotInTeam)?;
        let kind = ChatKind::Member(from);
        self.push(
            t,
            ChatLine {
                at_ms,
                kind,
                text: text.to_owned(),
            },
        );
        Ok(())
    }

    /// 系统消息。
    pub fn system(&mut self, team: TeamId, text: &str, at_ms: u64) {
        let kind = ChatKind::System;
        self.push(
            team,
            ChatLine {
                at_ms,
                kind,
                text: text.to_owned(),
            },
        );
    }

    /// 分享路标到自己队伍的频道。
    pub fn share_waypoint(
        &mut self,
        reg: &Registry,
        from: PlayerId,
        at: BlockPos,
        at_ms: u64,
    ) -> Result<(), ChatError> {
        let t = reg.team_of(from).ok_or(ChatError::NotInTeam)?;
        let kind = ChatKind::Waypoint {
            by: from,
            at: [at.x, at.y, at.z],
        };
        self.push(
            t,
            ChatLine {
                at_ms,
                kind,
                text: String::new(),
            },
        );
        Ok(())
    }

    /// 读自己队伍的频道，不在队伍则为空。
    pub fn read(&self, reg: &Registry, who: PlayerId) -> &[ChatLine] {
        reg.team_of(who)
            .and_then(|t| self.0.get(&t))
            .map_or(&[], Vec::as_slice)
    }
}

/// 挂机标记：超过空闲阈值没有操作的玩家被标记。
#[derive(Debug)]
pub struct AfkTracker {
    idle_ms: u64,
    last: BTreeMap<PlayerId, u64>,
}

impl AfkTracker {
    /// 阈值由调用方给出（设计未定，见分片说明）。
    pub fn new(idle_ms: u64) -> Self {
        Self {
            idle_ms,
            last: BTreeMap::new(),
        }
    }

    /// 玩家有操作（也用于上线登记）。
    pub fn touch(&mut self, p: PlayerId, now_ms: u64) {
        self.last.insert(p, now_ms);
    }

    /// 玩家下线。
    pub fn leave(&mut self, p: PlayerId) {
        self.last.remove(&p);
    }

    /// 是否已被标记为挂机。
    pub fn is_afk(&self, p: PlayerId, now_ms: u64) -> bool {
        self.last
            .get(&p)
            .is_some_and(|&t| now_ms.saturating_sub(t) >= self.idle_ms)
    }

    /// “多数人睡觉”：挂机者不计入总人数；睡着的人本就不会操作，也不算挂机。
    pub fn majority_asleep(&self, now_ms: u64, sleeping: &BTreeSet<PlayerId>) -> bool {
        let counted = |p: &PlayerId| sleeping.contains(p) || !self.is_afk(*p, now_ms);
        let total = self.last.keys().filter(|p| counted(p)).count();
        let asleep = self
            .last
            .keys()
            .filter(|p| sleeping.contains(p) && counted(p))
            .count();
        total > 0 && asleep * 2 > total
    }
}

/// 进入领地时显示的标题。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnterTitle {
    /// 领地所属队伍。
    pub team: TeamId,
    /// 标题文字：队伍自定义，否则是队伍名。
    pub text: String,
    /// 队伍颜色（RGB），未设置为 None。
    pub color: Option<u32>,
}

/// 队伍自定义的进入标题。
#[derive(Default, Debug)]
pub struct EnterTitles(BTreeMap<TeamId, (String, Option<u32>)>);

impl EnterTitles {
    /// 空表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 队伍成员自定义标题文字与颜色。
    pub fn set(
        &mut self,
        reg: &Registry,
        by: PlayerId,
        text: &str,
        color: Option<u32>,
    ) -> Result<(), ChatError> {
        let t = reg.team_of(by).ok_or(ChatError::NotInTeam)?;
        self.0.insert(t, (text.to_owned(), color));
        Ok(())
    }

    /// 从 `from` 走到 `to`：进入另一支队伍的领地时给出标题，同一领地内移动与离开领地都没有。
    pub fn on_move(
        &self,
        reg: &Registry,
        from: BlockPos,
        to: BlockPos,
        team_name: &dyn Fn(TeamId) -> String,
    ) -> Option<EnterTitle> {
        let team = reg.owner_at(to)?;
        if reg.owner_at(from) == Some(team) {
            return None;
        }
        let (text, color) = match self.0.get(&team) {
            Some((t, c)) => (t.clone(), *c),
            None => (team_name(team), None),
        };
        Some(EnterTitle { team, text, color })
    }
}

/// 圈地界面里一个区块的显示。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellView {
    /// 无主。
    Free,
    /// 自己队伍的领地。
    Mine,
    /// 他人领地。
    Other(TeamId),
}

/// 单人游戏隐藏圈地界面。
pub fn claim_map_visible(single_player: bool) -> bool {
    !single_player
}

/// 圈地界面里某区块的显示。
pub fn claim_cell(reg: &Registry, who: PlayerId, c: Col) -> CellView {
    match reg.owner_at(BlockPos::new(
        c.x.saturating_mul(16),
        0,
        c.z.saturating_mul(16),
    )) {
        None => CellView::Free,
        Some(t) if reg.team_of(who) == Some(t) => CellView::Mine,
        Some(t) => CellView::Other(t),
    }
}

/// 队伍面板的额度显示。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TeamPanel {
    /// 队伍。
    pub team: TeamId,
    /// 已用区块。
    pub used: u32,
    /// 共享额度（成员数乘基础额度）。
    pub cap: u32,
}

/// 玩家所在队伍的面板数据，不在队伍则为 None。
pub fn team_panel(reg: &Registry, who: PlayerId) -> Option<TeamPanel> {
    let team = reg.team_of(who)?;
    let (used, cap) = reg.quota(team);
    Some(TeamPanel { team, used, cap })
}
