//! 电网里的设备客户端：每次求解前让成形设备按游戏时间推进，把产出放进发电缓冲或设成常开输出。

use crate::device::{Device, Ids, Run, Supply};
use crate::kind::{port_rating, Kind};
use crate::ports::Ports;
use mw_power::{Grid, LoadReq, Port, Power, PowerClient};
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

/// 发电缓冲能放多少秒的满功率输出。
pub const BUFFER_SECONDS: u64 = 10;

/// 一个发电口：位置、供电档位与电网里的发电源编号。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Outlet {
    pub pos: BlockPos,
    pub tier: u8,
    pub index: Option<usize>,
    /// 负载设备口在电网里的当前端口（节点会随电缆改动变，每次求解前重读）。
    pub port: Option<Port>,
}

impl Outlet {
    fn rating(&self) -> Power {
        port_rating(self.tier)
    }

    pub(crate) fn buffer(&self) -> u64 {
        self.rating() * BUFFER_SECONDS * 1000
    }
}

/// 一座成形设备。
pub(crate) struct Plant {
    pub kind: Kind,
    pub device: Box<dyn Device>,
    pub ports: Ports,
    pub outlets: Vec<Outlet>,
    /// 设备推进到的游戏毫秒。
    pub last_ms: u64,
    /// 电网上次授予的功率（单位/秒），只有负载设备用。
    pub granted: u64,
}

/// 全部成形设备，宿主与电网客户端共用。
#[derive(Clone, Default)]
pub(crate) struct Plants {
    pub rows: Arc<RwLock<BTreeMap<BlockPos, Plant>>>,
    pub ids: Arc<Ids>,
}

impl PowerClient for Plants {
    fn refuel(&mut self, grid: &mut Grid, now_ms: u64) {
        let mut rows = self.rows.write().unwrap_or_else(|e| e.into_inner());
        for plant in rows.values_mut() {
            let dt_ms = now_ms.saturating_sub(plant.last_ms);
            if plant.outlets.iter().any(|o| o.index.is_none()) {
                continue;
            }
            let load = plant.kind.is_load();
            if load {
                for o in &mut plant.outlets {
                    o.port = o.index.map(|i| grid.spec().stores[i].port);
                }
            }
            let room: u64 = if load {
                0
            } else {
                plant
                    .outlets
                    .iter()
                    .map(|o| o.buffer().saturating_sub(grid.fuel(o.index.unwrap_or(0))))
                    .sum()
            };
            let cap: u64 = plant.outlets.iter().map(Outlet::rating).sum();
            let supply = plant.device.run(Run {
                dt_ms,
                room_mu: room,
                cap,
                grid_units: plant.granted,
                ports: &plant.ports,
                ids: &self.ids,
            });
            plant.last_ms = plant.last_ms.max(now_ms);
            match supply {
                Supply::Fuel(_) if load => {}
                Supply::Fuel(mu) => {
                    // 各口的缓冲平均加：空位小的先装满，余量再平分给其余的口，顺序固定。
                    let mut rooms: Vec<(usize, u64)> = plant
                        .outlets
                        .iter()
                        .map(|o| {
                            let i = o.index.unwrap_or(0);
                            (i, o.buffer().saturating_sub(grid.fuel(i)))
                        })
                        .collect();
                    rooms.sort_by_key(|&(_, room)| room);
                    let mut left = mu;
                    let mut n = rooms.len() as u64;
                    for (i, room) in rooms {
                        let add = room.min(left / n.max(1));
                        grid.add_fuel(i, add);
                        left -= add;
                        n -= 1;
                    }
                    // 整除剩下的零头给还有空位的第一个口。
                    for o in &plant.outlets {
                        let i = o.index.unwrap_or(0);
                        let add = left.min(o.buffer().saturating_sub(grid.fuel(i)));
                        grid.add_fuel(i, add);
                        left -= add;
                    }
                }
                Supply::Free(units) => {
                    for o in &plant.outlets {
                        let share =
                            u128::from(units) * u128::from(o.rating()) / u128::from(cap.max(1));
                        grid.set_free_output(
                            o.index.unwrap_or(0),
                            u64::try_from(share).unwrap_or(0),
                        );
                    }
                }
            }
        }
    }

    fn requests(&self, _now_ms: u64) -> Vec<LoadReq> {
        let rows = self.rows.read().unwrap_or_else(|e| e.into_inner());
        rows.values().flat_map(loads).collect()
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        let rows = self.rows.read().unwrap_or_else(|e| e.into_inner());
        rows.values()
            .filter_map(|p| p.device.next_event_ms(now_ms))
            .min()
    }

    fn step(&mut self, _now_ms: u64, granted: &[Power]) {
        let mut rows = self.rows.write().unwrap_or_else(|e| e.into_inner());
        let mut granted = granted.iter();
        for plant in rows.values_mut() {
            let reqs = loads(plant);
            plant.granted = reqs
                .iter()
                .zip(granted.by_ref())
                .filter(|(r, g)| **g >= r.demand)
                .map(|(r, _)| r.demand)
                .sum();
        }
    }
}

/// 负载设备向电网申请的功率：总需求平均分给各个能量口，每个口一份“要么全给要么不给”的申请。
fn loads(plant: &Plant) -> Vec<LoadReq> {
    if !plant.kind.is_load() || plant.outlets.is_empty() {
        return Vec::new();
    }
    let cap: u64 = plant.outlets.iter().map(Outlet::rating).sum();
    let each = plant
        .device
        .demand(cap)
        .div_ceil(plant.outlets.len() as u64);
    plant
        .outlets
        .iter()
        .filter_map(|o| {
            Some(LoadReq {
                id: 0,
                port: o.port?,
                min_tier: 0,
                demand: each,
            })
        })
        .filter(|r| r.demand > 0)
        .collect()
}
