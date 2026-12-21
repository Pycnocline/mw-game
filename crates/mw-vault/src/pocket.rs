//! 随身终端：用电池供电，绑定一张网络，在接入点覆盖内使用。
//!
//! 每次操作重新检查绑定、权限、覆盖与电量；成功操作及其扣电和结果一起记录，
//! 失败不扣电；按操作编号去重，重发只返回原结果，不重新扣电。

use std::collections::{BTreeMap, VecDeque};

use crate::access::{Acl, Perm, PlayerId};
use crate::federation::NetId;
use crate::wireless::{covered, AccessPoint, Area};
use crate::Cell;

pub const BATTERY_FULL: u32 = 2_000;
pub const OPEN_COST: u32 = 10;
pub const OP_COST: u32 = 2;
/// 保留最近多少次操作的结果供重发核对。更早的操作编号会被当成新操作。
pub const DONE_KEPT: usize = 1_024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PocketError {
    Unbound,
    /// 绑定者和当前持有者的权限交集里没有所需权限。
    Permission,
    /// 不在覆盖内，或没有在线的接入点。
    OutOfRange,
    /// 电量不足。
    Battery,
    /// 同一操作编号改了参数。
    Mismatch,
}

/// 一次操作的环境：谁在用、在哪里、网络与权限。
pub struct Ctx<'a> {
    pub holder: PlayerId,
    pub area: Area,
    pub pos: Cell,
    pub acl: &'a Acl,
    pub points: &'a [AccessPoint],
}

/// 操作编号的去重结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gate {
    /// 第一次见到，可以执行。
    Proceed,
    /// 已执行过，原结果在此。
    Replay(u64),
}

#[derive(Clone, Debug)]
pub struct Pocket {
    pub battery: u32,
    bound: Option<(NetId, PlayerId)>,
    done: BTreeMap<u64, (u64, u64)>,
    /// `done` 里的操作编号，按首次完成的先后。
    order: VecDeque<u64>,
}

impl Pocket {
    pub fn new() -> Self {
        Self {
            battery: BATTERY_FULL,
            bound: None,
            done: BTreeMap::new(),
            order: VecDeque::new(),
        }
    }

    /// 在网络的任一终端上绑定。一个随身终端同时只绑一张网络。
    pub fn bind(&mut self, net: NetId, by: PlayerId) {
        self.bound = Some((net, by));
        self.done.clear();
        self.order.clear();
    }

    pub fn bound_net(&self) -> Option<NetId> {
        self.bound.map(|b| b.0)
    }

    fn net_and_perm(&self, ctx: &Ctx, need: Perm) -> Result<NetId, PocketError> {
        let (net, by) = self.bound.ok_or(PocketError::Unbound)?;
        if !ctx.acl.shared(by, ctx.holder).has(need) {
            return Err(PocketError::Permission);
        }
        if !covered(ctx.points, net, ctx.area, ctx.pos) {
            return Err(PocketError::OutOfRange);
        }
        Ok(net)
    }

    /// 打开界面：至少有 10 单位电量，成功后扣 10。放下或关闭界面后不再耗电。
    pub fn open(&mut self, ctx: &Ctx) -> Result<NetId, PocketError> {
        let net = self.net_and_perm(ctx, Perm::VIEW)?;
        if self.battery < OPEN_COST {
            return Err(PocketError::Battery);
        }
        self.battery -= OPEN_COST;
        Ok(net)
    }

    /// 执行一次存取或下单前的检查。重发的操作只核对访问权，不再要求电量也不再扣费。
    pub fn gate(
        &self,
        op: u64,
        fingerprint: u64,
        need: Perm,
        ctx: &Ctx,
    ) -> Result<Gate, PocketError> {
        self.net_and_perm(ctx, need)?;
        match self.done.get(&op) {
            Some(&(fp, result)) if fp == fingerprint => Ok(Gate::Replay(result)),
            Some(_) => Err(PocketError::Mismatch),
            None if self.battery < OP_COST => Err(PocketError::Battery),
            None => Ok(Gate::Proceed),
        }
    }

    /// 操作成功后调用：扣 2 单位并记下结果。失败的操作不调用，不扣电。
    /// 只留最近 [`DONE_KEPT`] 次，内存不随使用时间增长。
    pub fn commit(&mut self, op: u64, fingerprint: u64, result: u64) {
        if self.done.insert(op, (fingerprint, result)).is_none() {
            self.battery = self.battery.saturating_sub(OP_COST);
            self.order.push_back(op);
            if self.order.len() > DONE_KEPT {
                if let Some(old) = self.order.pop_front() {
                    self.done.remove(&old);
                }
            }
        }
    }

    pub fn recharge(&mut self) {
        self.battery = BATTERY_FULL;
    }
}

impl Default for Pocket {
    fn default() -> Self {
        Self::new()
    }
}
