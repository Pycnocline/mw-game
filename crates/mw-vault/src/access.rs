//! 权限：网络的每一次查询、存取与下单都按操作者的权限逐项授权。

use std::collections::BTreeMap;

pub type PlayerId = u64;

/// 权限位。网络对每个操作者各记一组。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Perm(pub u8);

impl Perm {
    pub const NONE: Perm = Perm(0);
    /// 看库存。
    pub const VIEW: Perm = Perm(1);
    /// 存入。
    pub const INSERT: Perm = Perm(2);
    /// 取出。
    pub const EXTRACT: Perm = Perm(4);
    /// 请求制作。
    pub const CRAFT: Perm = Perm(8);
    /// 改设置：优先级、白名单、接口、隧道、权限。
    pub const MANAGE: Perm = Perm(16);
    pub const ALL: Perm = Perm(31);

    pub fn has(self, other: Perm) -> bool {
        self.0 & other.0 == other.0
    }

    pub fn and(self, other: Perm) -> Perm {
        Perm(self.0 & other.0)
    }

    pub fn or(self, other: Perm) -> Perm {
        Perm(self.0 | other.0)
    }
}

/// 一张网络的权限表。没有登记的人没有任何权限。
#[derive(Clone, Debug, Default)]
pub struct Acl {
    members: BTreeMap<PlayerId, Perm>,
}

impl Acl {
    pub fn new(owner: PlayerId) -> Self {
        Self {
            members: BTreeMap::from([(owner, Perm::ALL)]),
        }
    }

    pub fn perm(&self, who: PlayerId) -> Perm {
        self.members.get(&who).copied().unwrap_or(Perm::NONE)
    }

    /// 只有持有管理权限的人能改权限表，且不能收回最后一个管理者的管理权。
    pub fn set(&mut self, by: PlayerId, who: PlayerId, perm: Perm) -> bool {
        if !self.perm(by).has(Perm::MANAGE) {
            return false;
        }
        let managers = self
            .members
            .iter()
            .filter(|(_, p)| p.has(Perm::MANAGE))
            .count();
        if self.perm(who).has(Perm::MANAGE) && !perm.has(Perm::MANAGE) && managers == 1 {
            return false;
        }
        if perm == Perm::NONE {
            self.members.remove(&who);
        } else {
            self.members.insert(who, perm);
        }
        true
    }

    /// 随身终端：按绑定者与当前持有者两人权限的交集判定，只读者借不到写权限。
    pub fn shared(&self, bound_by: PlayerId, holder: PlayerId) -> Perm {
        self.perm(bound_by).and(self.perm(holder))
    }

    /// 按操作者编号升序遍历权限表条目。
    pub fn entries(&self) -> impl Iterator<Item = (PlayerId, Perm)> + '_ {
        self.members.iter().map(|(&id, &perm)| (id, perm))
    }

    /// 从序列化条目重建权限表，自动忽略空权限条目。
    pub fn from_entries(iter: impl IntoIterator<Item = (PlayerId, Perm)>) -> Self {
        let members = iter
            .into_iter()
            .filter(|(_, perm)| *perm != Perm::NONE)
            .collect();
        Self { members }
    }
}
