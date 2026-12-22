//! 供料口后面的机器：订单的料送进工厂机器的输入格，产物从输出格收走。

use std::collections::BTreeSet;

use crate::VaultNet;
use mw_factory_host::FactoryState as Factory;
use mw_items::{ItemId, ItemRegistry};
use mw_machine::{Block, MachineView, Status};
use mw_power::Wait;
use mw_vault::card::{Amount, MachineId};
use mw_vault::dispatch::Endpoints;
use mw_vault::engine::Stall;
use mw_vault::media::Medium;
use mw_vault::vault::Stock;
use mw_vault_site::Providers;
use mw_world::{BlockAccess, BlockPos};

const AROUND: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

pub(crate) struct Machines<'a> {
    factory: Option<&'a mut Factory>,
    world: &'a dyn BlockAccess,
    providers: &'a Providers,
    items: &'a ItemRegistry,
    /// 被别的订单占着的机器。
    busy: BTreeSet<MachineId>,
}

/// 供料口挨着的第一台机器。
pub(crate) fn neighbor(factory: Option<&Factory>, at: BlockPos) -> Option<BlockPos> {
    let machines = &factory?.industry.shop.factory.machines;
    AROUND
        .iter()
        .map(|&d| at.offset(d))
        .find(|&p| machines.machine_at(p).is_some())
}

impl<'a> Machines<'a> {
    pub fn new(
        factory: Option<&'a mut Factory>,
        world: &'a dyn BlockAccess,
        providers: &'a Providers,
        items: &'a ItemRegistry,
        busy: BTreeSet<MachineId>,
    ) -> Self {
        Self {
            factory,
            world,
            providers,
            items,
            busy,
        }
    }

    /// 供料口还在且挨着机器时，机器的位置。区块没载入时当作不在。
    fn place(&self, machine: MachineId) -> Option<BlockPos> {
        let port = self.providers.position(machine)?;
        self.world.block(port)?;
        neighbor(self.factory.as_deref(), port)
    }
}

impl Machines<'_> {
    /// 库网用的物品编号换成工厂表里的编号。
    fn factory_item(&self, key: u32) -> Option<u32> {
        let items = self.items;
        if key as usize >= items.len() {
            return None;
        }
        let name = &items.get(ItemId(key)).key;
        Some(self.factory.as_ref()?.industry.items().id(name)?.0)
    }
}

impl Endpoints for Machines<'_> {
    /// 供料口拆掉、或旁边不再是机器，才算没了；区块没载入不算。
    fn exists(&self, machine: MachineId) -> bool {
        match self.providers.position(machine) {
            Some(port) => {
                self.world.block(port).is_none()
                    || neighbor(self.factory.as_deref(), port).is_some()
            }
            None => false,
        }
    }

    fn feed(&mut self, machine: MachineId, inputs: &[Amount]) -> Result<(), Stall> {
        if self.busy.contains(&machine) {
            return Err(Stall::Busy);
        }
        let pos = self.place(machine).ok_or(Stall::Isolated)?;
        let list: Vec<(u32, u32)> = inputs
            .iter()
            .map(|a| {
                let n = u32::try_from(a.qty).ok()?;
                let item = (a.medium == Medium::Item).then(|| self.factory_item(a.key))?;
                Some((item?, n))
            })
            .collect::<Option<_>>()
            .ok_or(Stall::Isolated)?;
        let factory = self.factory.as_deref_mut().ok_or(Stall::Isolated)?;
        factory
            .industry
            .with_machine(pos, |m| {
                if list.iter().any(|&(k, n)| m.input.space(k) < n) {
                    return Err(Stall::OutputFull);
                }
                for &(k, n) in &list {
                    m.input.insert(k, n);
                }
                Ok(())
            })
            .ok_or(Stall::Isolated)?
    }

    fn collect(&mut self, machine: MachineId, want: Amount) -> u64 {
        let item = (want.medium == Medium::Item)
            .then(|| self.factory_item(want.key))
            .flatten();
        let (Some(pos), Some(item)) = (self.place(machine), item) else {
            return 0;
        };
        let n = u32::try_from(want.qty).unwrap_or(u32::MAX);
        self.factory
            .as_deref_mut()
            .and_then(|f| f.industry.with_machine(pos, |m| m.output.extract(item, n)))
            .map_or(0, u64::from)
    }

    fn stalled(&self, machine: MachineId) -> Option<Stall> {
        let pos = self.place(machine)?;
        let factory = &self.factory.as_ref()?.industry.shop.factory;
        let id = factory.machines.machine_at(pos)?;
        match factory.plant.machine(id).status() {
            Status::Paused(Wait::None) | Status::Running => None,
            Status::Paused(_) => Some(Stall::NoPower),
            Status::Idle(Block::OutputFull(_)) => Some(Stall::OutputFull),
            Status::Idle(_) => None,
        }
    }
}

impl VaultNet {
    /// 全部订单按游戏时间走一步：推进引擎、送料收料、把放不下的再试一次。
    pub fn tick_orders(
        &mut self,
        mut factory: Option<&mut Factory>,
        world: &dyn BlockAccess,
        items: &ItemRegistry,
        dt_ms: u64,
    ) {
        self.tick_keeps(dt_ms, items, factory.as_deref());
        self.tick_compute(dt_ms);
        if let Some(factory) = factory.as_deref_mut() {
            self.tick_machine_ports(factory, world, dt_ms);
        }
        if self.orders.list.is_empty() {
            return;
        }
        let mut orders = std::mem::take(&mut self.orders);
        let providers = self.providers.clone();
        let mut busy: BTreeSet<MachineId> = orders
            .list
            .iter()
            .flat_map(|o| o.dispatch.holding(&o.engine))
            .collect();
        for o in &mut orders.list {
            let live = o.live();
            // 还在排队的订单不走时间。
            let waiting = live && !self.compute.granted(o.id);
            if !live && o.engine.overflow.is_empty() {
                continue;
            }
            let Some(mut stock) = self.stock(o.term) else {
                continue;
            };
            retry_overflow(&mut o.engine.overflow, &mut stock);
            if waiting {
                continue;
            }
            o.engine.advance(o.engine.now_ms() + dt_ms, &mut stock);
            let mine: BTreeSet<MachineId> = o.dispatch.holding(&o.engine).collect();
            let others = busy.difference(&mine).copied().collect();
            let mut ends = Machines::new(factory.as_deref_mut(), world, &providers, items, others);
            o.dispatch.tick(&mut o.engine, &mut ends, &mut stock);
            busy.extend(o.dispatch.holding(&o.engine));
        }
        self.orders = orders;
    }
}

fn retry_overflow(
    overflow: &mut std::collections::BTreeMap<(Medium, u32), u64>,
    stock: &mut dyn Stock,
) {
    overflow.retain(|&(m, k), n| {
        *n = stock.insert(m, k, *n).rest;
        *n > 0
    });
}
