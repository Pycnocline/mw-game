//! 每个容器的设备身份是六个固定接口，另有一个内置排出口。
//! 只在接线时查坐标。运行中的每次取放只读一次本格的位图。

use super::{Actor, Lock};
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, RwLock};

/// 1 至 6 分别对应 +X、-X、+Y、-Y、+Z、-Z，7 为缓冲箱内置排出器。
pub const PORTS: u32 = 7;

type Masks = BTreeMap<[i32; 3], Arc<AtomicU8>>;

/// 一个维度里已有放置者的箱罐。只共享设备权限，不暴露玩家名单。
#[derive(Clone, Default, Debug)]
pub struct Ports(Arc<RwLock<Masks>>);

/// 已接通的设备，锁变更后下一次取放立即生效。
#[derive(Clone, Debug)]
pub struct Permit {
    mask: Arc<AtomicU8>,
    bit: u8,
}

impl Permit {
    /// 允许当前方向的设备读写。
    pub fn allows(&self) -> bool {
        self.mask.load(Ordering::Acquire) & self.bit != 0
    }
}

impl Ports {
    /// 放置或提交授权变更。未上锁时各面都可用。
    pub fn update(&self, pos: [i32; 3], lock: Option<&Lock>) {
        let mask = (1..=PORTS)
            .filter(|&id| lock.is_none_or(|l| l.allows(Actor::Device(id))))
            .fold(u8::from(lock.is_some()), |m, id| m | (1 << id));
        self.0
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .entry(pos)
            .or_default()
            .store(mask, Ordering::Release);
    }

    /// 位零标记已上锁。地形编辑也检查这一位，防止绕过动作直接改块。
    pub fn locked(&self, pos: BlockPos) -> bool {
        self.0
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(&[pos.x, pos.y, pos.z])
            .is_some_and(|m| m.load(Ordering::Acquire) & 1 != 0)
    }

    /// 拆除后关闭旧句柄，原地放置的新容器会分到独立的权限。
    pub fn remove(&self, pos: [i32; 3]) {
        if let Some(old) = self
            .0
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&pos)
        {
            old.store(0, Ordering::Release);
        }
    }

    /// 接入相邻设备，内置排出器用本格。无放置者的旧容器不挂检查器。
    pub fn connect(&self, pos: BlockPos, device: BlockPos) -> Option<Permit> {
        let mask = self
            .0
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(&[pos.x, pos.y, pos.z])?
            .clone();
        let id = match [
            device.x.saturating_sub(pos.x),
            device.y.saturating_sub(pos.y),
            device.z.saturating_sub(pos.z),
        ] {
            [1, 0, 0] => 1,
            [-1, 0, 0] => 2,
            [0, 1, 0] => 3,
            [0, -1, 0] => 4,
            [0, 0, 1] => 5,
            [0, 0, -1] => 6,
            [0, 0, 0] => PORTS,
            _ => 0,
        };
        Some(Permit {
            mask,
            bit: if id == 0 { 0 } else { 1 << id },
        })
    }
}
