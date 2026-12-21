//! 每个容器的设备身份是六个固定接口，另有一个内置排出口。
//! 只在接线时查坐标。运行中的每次取放只读一次本格的位图。

use super::{Actor, Lock};
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, RwLock};

/// 1 至 6 分别对应 +X、-X、+Y、-Y、+Z、-Z，7 为缓冲箱内置排出器。
pub const PORTS: u32 = 7;

type Pos = [i32; 3];

#[derive(Default, Debug)]
struct Masks {
    placed: BTreeMap<Pos, Arc<AtomicU8>>,
    // 服务端的缓存按位置刷新。只保留有管线连接的位置和接入计数。
    cached: BTreeMap<Pos, (Arc<AtomicU8>, usize)>,
}

impl Masks {
    fn publish(&self, pos: Pos, value: u8) {
        if let Some((mask, _)) = self.cached.get(&pos) {
            mask.store(value, Ordering::Release);
        }
    }
}

#[derive(Debug)]
struct Subscription {
    masks: Arc<RwLock<Masks>>,
    pos: Pos,
}

impl Drop for Subscription {
    fn drop(&mut self) {
        let mut masks = self.masks.write().unwrap_or_else(|e| e.into_inner());
        if let Some((_, count)) = masks.cached.get_mut(&self.pos) {
            *count -= 1;
            if *count == 0 {
                masks.cached.remove(&self.pos);
            }
        }
    }
}

/// 一个维度里已有放置者的箱罐。只共享设备权限，不暴露玩家名单。
#[derive(Clone, Default, Debug)]
pub struct Ports {
    masks: Arc<RwLock<Masks>>,
    mirror: bool,
}

/// 已接通的设备，锁变更后下一次取放立即生效。
#[derive(Clone, Debug)]
pub struct Permit {
    mask: Arc<AtomicU8>,
    bit: u8,
    _subscription: Option<Arc<Subscription>>,
}

impl Permit {
    /// 允许当前方向的设备读写。
    pub fn allows(&self) -> bool {
        self.mask.load(Ordering::Acquire) & self.bit != 0
    }
}

impl Ports {
    /// 服务端两次推进间原地换箱时，缓存仍在原位，已接的管线要跟随新箱的授权。
    pub fn for_mirror(&self) -> Self {
        Self {
            masks: self.masks.clone(),
            mirror: true,
        }
    }

    /// 放置或提交授权变更。未上锁时各面都可用。
    pub fn update(&self, pos: [i32; 3], lock: Option<&Lock>) {
        let mask = (1..=PORTS)
            .filter(|&id| lock.is_none_or(|l| l.allows(Actor::Device(id))))
            .fold(u8::from(lock.is_some()), |m, id| m | (1 << id));
        let mut masks = self.masks.write().unwrap_or_else(|e| e.into_inner());
        masks.publish(pos, mask);
        masks
            .placed
            .entry(pos)
            .or_default()
            .store(mask, Ordering::Release);
    }

    /// 位零标记已上锁。地形编辑也检查这一位，防止绕过动作直接改块。
    pub fn locked(&self, pos: BlockPos) -> bool {
        self.masks
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .placed
            .get(&[pos.x, pos.y, pos.z])
            .is_some_and(|m| m.load(Ordering::Acquire) & 1 != 0)
    }

    /// 拆除后关闭旧句柄，原地放置的新容器会分到独立的权限。
    pub fn remove(&self, pos: [i32; 3]) {
        let mut masks = self.masks.write().unwrap_or_else(|e| e.into_inner());
        masks.publish(pos, 0);
        if let Some(old) = masks.placed.remove(&pos) {
            old.store(0, Ordering::Release);
        }
    }

    /// 接入相邻设备，内置排出器用本格。服务端缓存即使暂时无主也要跟踪换箱。
    pub fn connect(&self, pos: BlockPos, device: BlockPos) -> Option<Permit> {
        let key = [pos.x, pos.y, pos.z];
        let (mask, subscription) = if self.mirror {
            let mut masks = self.masks.write().unwrap_or_else(|e| e.into_inner());
            let initial = masks
                .placed
                .get(&key)
                .map_or(!1u8, |v| v.load(Ordering::Acquire));
            let (value, count) = masks
                .cached
                .entry(key)
                .or_insert_with(|| (Arc::new(AtomicU8::new(initial)), 0));
            *count += 1;
            let sub = Subscription {
                masks: self.masks.clone(),
                pos: key,
            };
            (value.clone(), Some(Arc::new(sub)))
        } else {
            let masks = self.masks.read().unwrap_or_else(|e| e.into_inner());
            (masks.placed.get(&key)?.clone(), None)
        };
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
            _subscription: subscription,
            bit: if id == 0 { 0 } else { 1 << id },
        })
    }
}
