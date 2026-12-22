//! 随身终端：手持它在无线接入点附近右键，就打开那张网络的终端。
//!
//! 接入点本身按终端算，占一条通道；覆盖半径取 `mw_vault` 的基础值。
//!
//! 绑定和电量按玩家记，不记在物品上：带着随身终端到任意终端或接入点跟前右键一次，
//! 就绑定那张网并充满电。经随身终端存取物品一次耗一格电，打开和查看不耗。
//! 绑定过以后随身终端只连那张网；绑定处的终端拆掉了就等于没绑定。增程件还没接。

use crate::VaultNet;
use mw_save::{Reader, StateStore, Writer};
use mw_vault::wireless::BASE_RADIUS;
use mw_world::BlockPos;
use std::collections::BTreeMap;

/// 充满一次能隔空存取的次数。
pub const POCKET_CHARGE: u32 = 2_000;
const DOMAIN: &str = "vault-pocket";
const VERSION: u8 = 1;

/// 随身终端的物品键。
pub const POCKET_ITEM: &str = "vault_tool_pocket";
/// 无线接入点的方块名。
pub const POINT_BLOCK: &str = "base:vault_wireless_point";

/// 离接入点 `point` 最远能用到的格距。
pub const POCKET_RADIUS: i32 = BASE_RADIUS as i32;

/// 站在 `feet` 这一格能否用到 `point` 处的接入点。
pub fn in_reach_of_point(point: BlockPos, feet: BlockPos) -> bool {
    distance_squared(point, feet) <= BASE_RADIUS * BASE_RADIUS
}

/// 两格之间直线距离的平方。
pub fn distance_squared(a: BlockPos, b: BlockPos) -> i64 {
    let d = |a: i32, b: i32| (i64::from(a) - i64::from(b)).pow(2);
    d(a.x, b.x) + d(a.y, b.y) + d(a.z, b.z)
}

#[derive(Default)]
pub(crate) struct Pockets {
    /// 玩家到（绑定处，用掉的电）。
    owners: BTreeMap<u64, (BlockPos, u32)>,
    /// 经随身终端打开着的单机窗口，不存盘。
    remote: Option<BlockPos>,
}

impl Pockets {
    fn save(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u8(VERSION).u32(self.owners.len() as u32);
        for (&who, &(anchor, used)) in &self.owners {
            w.u64(who).pos(anchor).u32(used);
        }
        w.finish()
    }

    fn load(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        if r.u8()? != VERSION {
            return Err("随身终端存档版本不认识".into());
        }
        let mut out = Self::default();
        for _ in 0..r.u32()? {
            let who = r.u64()?;
            let anchor = r.pos()?;
            out.owners.insert(who, (anchor, r.u32()?));
        }
        Ok(out)
    }
}

impl VaultNet {
    /// 玩家的随身终端还剩多少电。
    pub fn pocket_charge(&self, who: u64) -> u32 {
        let used = self.pockets.owners.get(&who).map_or(0, |o| o.1);
        POCKET_CHARGE.saturating_sub(used)
    }

    /// 玩家带着随身终端在 `pos` 跟前右键了终端：绑定并充满。返回有没有变化。
    pub fn pocket_dock(&mut self, who: u64, pos: BlockPos) -> bool {
        self.pockets.remote = None;
        if !self.site().online(pos) {
            return false;
        }
        let old = self.pockets.owners.insert(who, (pos, 0));
        old.is_none_or(|(anchor, used)| used > 0 || !self.same_net(anchor, pos))
    }

    /// 随身终端能不能连 `point` 所在的网。
    pub fn pocket_accepts(&self, who: u64, point: BlockPos) -> bool {
        let owner = self.pockets.owners.get(&who);
        owner.is_none_or(|&(anchor, _)| {
            self.site().net_of(anchor).is_none() || self.same_net(anchor, point)
        })
    }

    /// 经随身终端存取一次，扣一格电。没电时返回假。
    pub fn pocket_spend(&mut self, who: u64) -> bool {
        if self.pocket_charge(who) == 0 {
            return false;
        }
        // 没绑定过的，用过一次就绑在打开的地方。
        if let Some(anchor) = self.pockets.remote {
            self.pockets.owners.entry(who).or_insert((anchor, 0));
        }
        if let Some(owner) = self.pockets.owners.get_mut(&who) {
            owner.1 += 1;
        }
        true
    }

    /// 单机：`pos` 这个窗口是经随身终端打开的。
    pub fn pocket_opened(&mut self, pos: BlockPos) {
        self.pockets.remote = Some(pos);
    }

    /// 单机：`pos` 的窗口是不是经随身终端开的。
    pub fn pocket_is_remote(&self, pos: BlockPos) -> bool {
        self.pockets.remote == Some(pos)
    }

    pub(crate) fn save_pockets(&self, store: &mut dyn StateStore, failed: &mut Vec<String>) {
        if let Err(e) = store.write_state(DOMAIN, &self.pockets.save()) {
            failed.push(format!("{DOMAIN}：{e}"));
        }
    }

    pub(crate) fn load_pockets(&mut self, store: &mut dyn StateStore, failed: &mut Vec<String>) {
        let read = store.read_state(DOMAIN).map_err(|e| e.to_string());
        match read.and_then(|b| b.map(|b| Pockets::load(&b)).transpose()) {
            Ok(Some(pockets)) => self.pockets = pockets,
            Ok(None) => {}
            Err(e) => failed.push(format!("{DOMAIN}：{e}")),
        }
    }
}
