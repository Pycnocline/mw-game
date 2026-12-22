//! 货运发射台：右键清点钻机，之后每帧按全局时钟发货、到货。规则在 `mw_voyage::freight`。
//!
//! 燃料从本土起航控制台四面贴着的箱子里扣，到货也放进这些箱子。外域和本土各自停放着
//! 也照常结算。钻机只在清点时数一遍，改动钻机后再右键一次控制台。

use crate::chests::SharedChest;
use crate::game::VoxelGame;
use crate::i18n::{tr, tr_args};
use mw_items::{ItemId, ItemStack};
use mw_voyage::capsule::{self, Ship, SHIPS};
use mw_voyage::structures::{drill_layout, port_layout, CARGO_CONSOLE, REACH};
use mw_world::{BlockPos, BlockRegistry};
use mw_worldgen::dimension::DimensionId;

/// 控制台四面。
const SIDES: [[i32; 3]; 4] = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]];

impl VoxelGame {
    /// 右键货运控制台：清点附近钻机，开张或报告现状。
    pub(crate) fn open_port(&mut self, at: BlockPos) -> Result<String, String> {
        let Some(ship) = ship_to(self.active_dimension()) else {
            return Err(tr("play.voyage.port.outside"));
        };
        self.check_parts(port_layout(), at, "play.voyage.port.missing")?;
        let drills = self.count_drills(at, &format!("base:outcrop_{}", metal(ship)));
        if drills == 0 && self.dim.voyage.port.is_none() {
            return Err(tr("play.voyage.port.no_drill"));
        }
        let now = self.global_time_ms();
        self.dim.voyage.freight.set_drills(now, drills);
        self.dim.voyage.port = Some([at.x, at.y, at.z]);
        let f = &self.dim.voyage.freight;
        Ok(tr_args(
            "play.voyage.port.status",
            &[
                ("drills", &f.drills.to_string()),
                ("hold", &f.hold.to_string()),
                ("transit", &f.in_transit().to_string()),
                ("next", &(f.next_ms.saturating_sub(now) / 1000).to_string()),
            ],
        ))
    }

    /// 控制台周围搭好的钻机数。
    fn count_drills(&self, at: BlockPos, outcrop: &str) -> u32 {
        let Some(id) = self.registry().lookup(outcrop) else {
            return 0;
        };
        let mut n = 0;
        for x in -REACH..=REACH {
            for y in -REACH..=REACH {
                for z in -REACH..=REACH {
                    let cell = at.offset([x, y, z]);
                    if self.block(cell) == Some(id)
                        && self.check_parts(drill_layout(), cell, "").is_ok()
                    {
                        n += 1;
                    }
                }
            }
        }
        n
    }

    /// 每帧结算末尾：所有发射台发货到货。
    pub(crate) fn freight_tick(&mut self, notices: &mut Vec<String>) {
        self.drop_broken_port();
        let now = self.global_time_ms();
        let (chests, items) = self.home_chests();
        for ship in SHIPS {
            let Ok(id) = DimensionId::parse(ship.dimension) else {
                continue;
            };
            let station = if *self.dims.active() == id {
                &mut self.dim.voyage
            } else {
                match self.dims.parked_mut().find(|(d, _)| **d == id) {
                    Some((_, inst)) => &mut inst.voyage,
                    None => continue,
                }
            };
            if station.port.is_none() {
                continue;
            }
            let freight = &mut station.freight;
            freight.advance(now, ship.segments(), |need| {
                pay(&chests, items("coke"), items("coal"), need)
            });
            let Some(ore) = items(ship.ore) else {
                continue;
            };
            let got = freight.deliver(now, |cargo| store(&chests, ore, cargo));
            if got > 0 {
                notices.push(tr_args(
                    "play.voyage.port.arrived",
                    &[("count", &got.to_string())],
                ));
            }
        }
    }

    /// 玩家在场时发现控制台被拆了，发射台就停了。
    fn drop_broken_port(&mut self) {
        let Some([x, y, z]) = self.dim.voyage.port else {
            return;
        };
        let name = self.block_name(BlockPos::new(x, y, z));
        if name.is_some_and(|n| n != CARGO_CONSOLE) {
            self.dim.voyage.port = None;
            self.dim.voyage.freight = Default::default();
        }
    }

    /// 本土起航控制台四面的箱子，和按名字查物品编号。
    fn home_chests(&mut self) -> (Vec<SharedChest>, impl Fn(&str) -> Option<ItemId>) {
        let main = DimensionId::main();
        let inst = if *self.dims.active() == main {
            Some(&mut self.dim)
        } else {
            let mut parked = self.dims.parked_mut();
            parked.find(|(d, _)| **d == main).map(|(_, i)| i)
        };
        let mut found = Vec::new();
        let mut registry = None;
        if let Some(inst) = inst {
            let chests = &inst.simulation.state().base.chests;
            registry = Some(chests.items().clone());
            if let Some([x, y, z]) = inst.voyage.site {
                let console = BlockPos::new(x, y, z);
                let entries = chests.entries();
                let beside = SIDES.iter().map(|&s| console.offset(s));
                found.extend(beside.filter_map(|p| entries.get(&p).cloned()));
            }
        }
        (found, move |key: &str| {
            registry.as_ref().and_then(|r| r.id(key))
        })
    }
}

fn ship_to(id: &DimensionId) -> Option<Ship> {
    SHIPS.into_iter().find(|s| s.dimension == id.as_str())
}

/// 矿物名：物品键 `ore_x` 里的 `x`，露头方块叫 `outcrop_x`。
fn metal(ship: Ship) -> &'static str {
    ship.ore.strip_prefix("ore_").unwrap_or(ship.ore)
}

fn count(chests: &[SharedChest], item: Option<ItemId>) -> u32 {
    item.map_or(0, |i| {
        chests
            .iter()
            .map(|c| c.read().unwrap_or_else(|e| e.into_inner()).count_of(i.0))
            .sum()
    })
}

fn take(chests: &[SharedChest], item: Option<ItemId>, mut n: u32) {
    let Some(item) = item else {
        return;
    };
    for chest in chests {
        let mut c = chest.write().unwrap_or_else(|e| e.into_inner());
        for i in 0..c.slots().len() {
            let Some(s) = c.slots()[i].filter(|s| s.item == item && n > 0) else {
                continue;
            };
            let used = s.count.min(n);
            n -= used;
            c.set_slot(i, Some(s.with_count(s.count - used)));
        }
    }
}

fn pay(chests: &[SharedChest], coke: Option<ItemId>, coal: Option<ItemId>, need: u64) -> bool {
    let Some((a, b)) = capsule::pay(need, count(chests, coke), count(chests, coal)) else {
        return false;
    };
    take(chests, coke, a);
    take(chests, coal, b);
    true
}

/// 整舱放得下才放。
fn store(chests: &[SharedChest], item: ItemId, mut cargo: u32) -> bool {
    let room: u32 = chests
        .iter()
        .map(|c| {
            c.read()
                .unwrap_or_else(|e| e.into_inner())
                .space_for(item.0)
        })
        .sum();
    if room < cargo {
        return false;
    }
    for chest in chests {
        let mut c = chest.write().unwrap_or_else(|e| e.into_inner());
        for i in 0..c.slots().len() {
            if cargo == 0 {
                return true;
            }
            let held = match c.slots()[i] {
                None => 0,
                Some(s) if s.item == item && s.data.is_none() => s.count,
                Some(_) => continue,
            };
            let left = c.set_slot(i, Some(ItemStack::new(item, held + cargo)));
            cargo = left.map_or(0, |s| s.count);
        }
    }
    true
}
