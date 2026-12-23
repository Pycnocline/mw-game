//! 信件与邮箱：固定文字模板加最多 4 格附件，队友之间投递，离线也能收。

use crate::{PlayerId, Registry};
use mw_world::{BlockPos, Coord};
use serde::{Deserialize, Serialize};

/// 一封信最多带的附件格数。
pub const LETTER_SLOTS: usize = 4;

/// 一格附件。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attachment {
    /// 物品编号。
    pub item: u32,
    /// 数量，至少 1。
    pub count: u32,
}

/// 信件，文字只能选固定模板编号，不开放自由文字。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Letter {
    /// 寄信人。
    pub from: PlayerId,
    /// 收信人。
    pub to: PlayerId,
    /// 固定文字模板编号。
    pub template: u16,
    attachments: Vec<Attachment>,
}

/// 邮件错误。
#[derive(Debug, PartialEq, Eq)]
pub enum MailError {
    /// 附件超过 4 格。
    TooManyAttachments,
    /// 附件数量为 0。
    EmptyAttachment,
    /// 寄信人与收信人不是同一队伍。
    NotTeammates,
    /// 信不是寄给这个邮箱的主人。
    WrongMailbox,
    /// 邮箱不在主人所属队伍的领地内。
    NotInOwnClaim,
}

impl Letter {
    /// 写信：附件至多 [`LETTER_SLOTS`] 格，每格数量非零。
    pub fn new(
        from: PlayerId,
        to: PlayerId,
        template: u16,
        attachments: Vec<Attachment>,
    ) -> Result<Self, MailError> {
        if attachments.len() > LETTER_SLOTS {
            return Err(MailError::TooManyAttachments);
        }
        if attachments.iter().any(|a| a.count == 0) {
            return Err(MailError::EmptyAttachment);
        }
        Ok(Self {
            from,
            to,
            template,
            attachments,
        })
    }

    /// 附件。
    pub fn attachments(&self) -> &[Attachment] {
        &self.attachments
    }
}

/// 放在领地内的邮箱，属于一名玩家。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mailbox {
    owner: PlayerId,
    at: [Coord; 3],
    inbox: Vec<Letter>,
}

impl Mailbox {
    /// 放置：位置必须在主人所属队伍的领地内。
    pub fn place(reg: &Registry, owner: PlayerId, at: BlockPos) -> Result<Self, MailError> {
        let team = reg.team_of(owner);
        if team.is_none() || reg.owner_at(at) != team {
            return Err(MailError::NotInOwnClaim);
        }
        Ok(Self {
            owner,
            at: [at.x, at.y, at.z],
            inbox: Vec::new(),
        })
    }

    /// 邮箱位置。
    pub fn at(&self) -> BlockPos {
        BlockPos::new(self.at[0], self.at[1], self.at[2])
    }

    /// 主人。
    pub fn owner(&self) -> PlayerId {
        self.owner
    }

    /// 投递：寄信人与主人须同队；主人是否在线无关。
    pub fn deliver(&mut self, reg: &Registry, letter: Letter) -> Result<(), MailError> {
        if letter.to != self.owner {
            return Err(MailError::WrongMailbox);
        }
        let team = reg.team_of(letter.from);
        if team.is_none() || team != reg.team_of(self.owner) {
            return Err(MailError::NotTeammates);
        }
        self.inbox.push(letter);
        Ok(())
    }

    /// 未取信件数。
    pub fn pending(&self) -> usize {
        self.inbox.len()
    }

    /// 打开：一次性取出全部信件，之后邮箱为空。
    pub fn open(&mut self) -> Vec<Letter> {
        std::mem::take(&mut self.inbox)
    }
}
