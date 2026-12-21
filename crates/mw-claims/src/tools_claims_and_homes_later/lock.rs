//! 门锁与钥匙：绑定设置者与其队伍，钥匙与锁配对，重置作废旧钥匙。

use crate::{PlayerId, Registry, TeamId};
use serde::{Deserialize, Serialize};

/// 门锁编号，由接线方在放置时分配。
pub type LockId = u64;

/// 一把钥匙：只与一把门锁的某一代配对。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Key {
    /// 配对的门锁。
    pub lock: LockId,
    /// 门锁重置次数；重置后旧钥匙的代数对不上，作废。
    pub generation: u32,
}

/// 可能对门锁造成的伤害。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Harm {
    /// 爆炸。
    Explosion,
    /// 挖掘。
    Dig,
    /// 有人用扳手拆。
    Wrench(PlayerId),
}

/// 门锁操作错误。
#[derive(Debug, PartialEq, Eq)]
pub enum LockError {
    /// 只有所有者可以。
    NotOwner,
}

/// 装在门、活板、大门或箱子上的锁。不依赖领地，处处生效。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoorLock {
    id: LockId,
    owner: PlayerId,
    team: Option<TeamId>,
    generation: u32,
}

impl DoorLock {
    /// 由设置者装上，绑定其当前队伍（没有队伍则只绑个人）。
    pub fn new(id: LockId, owner: PlayerId, reg: &Registry) -> Self {
        Self {
            id,
            owner,
            team: reg.team_of(owner),
            generation: 0,
        }
    }

    /// 门锁编号。
    pub fn id(&self) -> LockId {
        self.id
    }

    /// 当前代的钥匙，装锁时交给设置者。
    pub fn key(&self) -> Key {
        Key {
            lock: self.id,
            generation: self.generation,
        }
    }

    /// 工作台复制：只有与当前代配对的钥匙才能复制，副本与原件等价。
    pub fn copy_key(&self, k: &Key) -> Option<Key> {
        self.accepts(k).then_some(*k)
    }

    /// 钥匙是否与这把锁的当前代配对。
    pub fn accepts(&self, k: &Key) -> bool {
        k.lock == self.id && k.generation == self.generation
    }

    /// 能否打开：持有配对钥匙，或是绑定队伍的成员，或是所有者本人。
    pub fn can_open(&self, who: PlayerId, reg: &Registry, held: &[Key]) -> bool {
        who == self.owner
            || held.iter().any(|k| self.accepts(k))
            || self.team.is_some() && reg.team_of(who) == self.team
    }

    /// 所有者在门锁处重置：返回新钥匙，旧钥匙全部作废。
    pub fn reset(&mut self, by: PlayerId) -> Result<Key, LockError> {
        if by != self.owner {
            return Err(LockError::NotOwner);
        }
        self.generation = self.generation.wrapping_add(1);
        Ok(self.key())
    }

    /// 受到伤害后门锁是否被拆除：爆炸与挖掘不受影响，只有所有者的扳手能拆。
    pub fn removed_by(&self, h: Harm) -> bool {
        matches!(h, Harm::Wrench(p) if p == self.owner)
    }
}
