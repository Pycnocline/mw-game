//! 管线与面件按接入方向取得独立的权限句柄。拒绝只表现为端点堵塞，在途货不重排。

use super::ChestAccess;
use mw_logistics::client::Shared;
use mw_logistics::logistics_x_later::Permit;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_machine::Factory;
use mw_world::{BlockPos, World};
use std::sync::{Arc, RwLock};

struct Guarded {
    store: Shared<dyn ItemStore>,
    permit: Permit,
}

impl ItemStore for Guarded {
    fn give(&mut self, stack: Stack) -> u32 {
        if !self.permit.allows() {
            return 0;
        }
        self.store
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .give(stack)
    }

    fn take(&mut self, max: u32, filter: &dyn Fn(u32) -> bool) -> Option<Stack> {
        if !self.permit.allows() {
            return None;
        }
        self.store
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .take(max, filter)
    }

    fn peek(&self, filter: &dyn Fn(u32) -> bool) -> Option<Stack> {
        if !self.permit.allows() {
            return None;
        }
        self.store
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .peek(filter)
    }

    fn held(&self, item: u32) -> Option<u32> {
        if !self.permit.allows() {
            return None;
        }
        self.store
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .held(item)
    }

    fn takeable(&self, item: u32) -> Option<u32> {
        if !self.permit.allows() {
            return None;
        }
        self.store
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .takeable(item)
    }

    fn fill_level(&self) -> Option<(u32, u32)> {
        if !self.permit.allows() {
            return None;
        }
        self.store
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .fill_level()
    }
}

pub(super) fn open(
    chests: &mut impl ChestAccess,
    world: &World,
    pos: BlockPos,
    device: BlockPos,
) -> Option<(usize, Shared<dyn ItemStore>)> {
    let (id, store) = chests.chest_endpoint(world, pos)?;
    Some((id, guard(chests, store, pos, device)))
}

fn guard(
    chests: &impl ChestAccess,
    store: Shared<dyn ItemStore>,
    pos: BlockPos,
    device: BlockPos,
) -> Shared<dyn ItemStore> {
    let Some(permit) = chests.ports().and_then(|p| p.connect(pos, device)) else {
        return store;
    };
    Arc::new(RwLock::new(Guarded { store, permit }))
}

/// [`ChestAccess::device_endpoint`] 加上按接入方向的授权核对。
pub fn open_device<C: ChestAccess>(
    chests: &mut C,
    world: &World,
    pos: BlockPos,
    peer: BlockPos,
) -> Option<Shared<dyn ItemStore>> {
    let store = chests.device_endpoint(world, pos)?;
    Some(guard(chests, store, pos, peer))
}

/// 一格的存储句柄：`source` 是取货端时给出物品表大小，机器据此取货；箱子按接入方向取句柄。
pub fn open_store<C: ChestAccess>(
    factory: &Factory,
    chests: &mut C,
    world: &World,
    pos: BlockPos,
    peer: BlockPos,
    source: Option<u32>,
) -> Option<Shared<dyn ItemStore>> {
    if let Some(id) = factory.machines.machine_at(pos) {
        let side = mw_machine::face_toward(pos, peer);
        return factory.sided_face(id, source.unwrap_or(0), side);
    }
    open(chests, world, pos, peer).map(|(_, store)| store)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_logistics::{
        fluid::{FluidLine, FluidSegment},
        logistics_x_later::{Actor, Lock, Ports},
        store::{Chest, Tank},
    };

    #[test]
    fn running_item_port_checks_every_transfer_and_replacement() {
        let ports = Ports::default();
        let pos = BlockPos::new(3, 4, 5);
        let key = [3, 4, 5];
        ports.update(key, None);
        let mut endpoint = Guarded {
            store: Arc::new(RwLock::new(Chest::new(1, 64))),
            permit: ports.connect(pos, pos.offset([1, 0, 0])).unwrap(),
        };
        let stack = Stack { item: 7, count: 5 };
        assert_eq!(endpoint.give(stack), 5);
        let mut lock = Lock::new(4);
        assert!(lock.grant(4, Actor::Device(2)));
        ports.update(key, Some(&lock));
        assert!(ports.locked(pos));
        assert!(endpoint.take(2, &|_| true).is_none());
        assert_eq!(endpoint.give(stack), 0);
        assert!(endpoint.peek(&|_| true).is_none());
        assert!(ports.connect(pos, pos.offset([-1, 0, 0])).unwrap().allows());
        assert!(lock.grant(4, Actor::Device(1)));
        ports.update(key, Some(&lock));
        assert_eq!(endpoint.take(2, &|_| true).unwrap().count, 2);
        assert!(lock.revoke(4, Actor::Device(1)));
        ports.update(key, Some(&lock));
        assert_eq!(endpoint.give(stack), 0);
        ports.remove(key);
        ports.update(key, None);
        assert!(!ports.locked(pos));
        assert_eq!(endpoint.give(stack), 0, "旧端点失效");
        assert!(ports.connect(pos, pos.offset([1, 0, 0])).unwrap().allows());
    }

    #[test]
    fn fluid_in_flight_waits_for_a_grant_without_losing_volume() {
        let ports = Ports::default();
        for x in [0, 2] {
            ports.update([x, 0, 0], None);
        }
        let mut line = FluidLine::new(vec![FluidSegment::tier(0)]);
        let pipe = BlockPos::new(1, 0, 0);
        line.bind_ports(
            ports.connect(BlockPos::new(0, 0, 0), pipe),
            ports.connect(BlockPos::new(2, 0, 0), pipe),
        );
        let (mut src, mut dst) = (Tank::new(500), Tank::new(500));
        src.fill(3, 500).unwrap();
        line.advance(50, &mut src, &mut dst);
        assert_eq!(line.in_transit(), 50);
        let lock = Lock::new(42);
        for x in [0, 2] {
            ports.update([x, 0, 0], Some(&lock));
        }
        line.advance(100, &mut src, &mut dst);
        assert_eq!(
            (src.amount(), line.in_transit(), dst.amount()),
            (450, 50, 0)
        );
        ports.update([2, 0, 0], None);
        line.advance(100, &mut src, &mut dst);
        assert_eq!(
            (src.amount(), line.in_transit(), dst.amount()),
            (450, 0, 50)
        );
    }
}
