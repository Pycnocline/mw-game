//! 载具上的电动机：贴着电缆的一格，每次电网求解时按操作杆申请功率，分到几成就出几成力。
//!
//! 电动机只是负载，不登记端子，所以不决定这段电网的电压档，什么档的电池都能带。要多少由宿主按
//! 驾驶情况给出，这里记下来、随存档走，读档或重放后用电量才对得上。

use crate::Factory;
use mw_power::{LoadReq, Port, Power, PowerClient, MAX_TIER};
use mw_save::{decode_entries, encode_entries, Persist, Reader, Writer};
use mw_world::{BlockPos, Face};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

const VERSION: u8 = 1;
/// 端口序号从这里往上排，与电网端子和探头、站点的序号都不重。
const SEQ: u32 = 1 << 30;
/// 电网对一份申请要么给足要么不给，所以一台电动机的用电拆成这么多份来要，不够时才能出部分力。
const PARTS: u64 = 10;
/// 分足时的份额。
const WHOLE: u64 = 1000;

/// 电动机用电的存档域。
pub const MOTORS_DOMAIN: &str = "motors";

struct Load {
    /// 要多少功率，大于 0。
    demand: Power,
    /// 旁边电缆的节点；没贴电缆为 `None`。
    node: Option<usize>,
    /// 最近一次求解分到千分之几。
    share: u32,
}

type Shared = Arc<Mutex<BTreeMap<BlockPos, Load>>>;

/// 电动机用电的登记表。
#[derive(Default)]
pub(crate) struct Motors {
    loads: Shared,
    installed: bool,
}

impl Motors {
    fn lock(&self) -> MutexGuard<'_, BTreeMap<BlockPos, Load>> {
        self.loads.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// 把用电拆成几份，加起来正好是 `demand`，每份都大于 0。
fn parts(demand: Power) -> impl Iterator<Item = Power> {
    let n = demand.clamp(1, PARTS);
    (0..n).map(move |i| demand / n + u64::from(i < demand % n))
}

struct Client(Shared);

impl PowerClient for Client {
    fn requests(&self, _now_ms: u64) -> Vec<LoadReq> {
        let loads = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let mut out = Vec::new();
        for load in loads.values() {
            let Some(node) = load.node else { continue };
            for demand in parts(load.demand) {
                let port = Port {
                    node,
                    tier: MAX_TIER,
                    width: 1,
                    seq: SEQ + out.len() as u32,
                };
                out.push(LoadReq {
                    id: 0,
                    port,
                    min_tier: 0,
                    demand,
                });
            }
        }
        out
    }

    fn next_event_ms(&self, _now_ms: u64) -> Option<u64> {
        None
    }

    fn step(&mut self, _now_ms: u64, granted: &[Power]) {
        let mut loads = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let mut granted = granted.iter();
        for load in loads.values_mut().filter(|l| l.node.is_some()) {
            let parts = parts(load.demand).count();
            let got: Power = granted.by_ref().take(parts).sum();
            load.share = (got.min(load.demand) * WHOLE / load.demand) as u32;
        }
    }
}

impl Factory {
    /// `pos` 处的电动机从现在起要多少功率，0 是松开油门或拆掉了。
    pub fn set_motor(&mut self, pos: BlockPos, demand: Power) {
        if demand == 0 {
            self.motors.lock().remove(&pos);
            return;
        }
        if !self.motors.installed {
            self.motors.installed = true;
            let client = Client(self.motors.loads.clone());
            self.plant.add_client(Box::new(client));
        }
        let new = || Load {
            demand,
            node: None,
            share: 0,
        };
        let mut loads = self.motors.lock();
        loads.entry(pos).or_insert_with(new).demand = demand;
    }

    /// 正在用电的电动机各要多少功率。
    pub fn motors(&self) -> BTreeMap<BlockPos, Power> {
        let loads = self.motors.lock();
        loads.iter().map(|(p, l)| (*p, l.demand)).collect()
    }

    /// `pos` 处的电动机最近分到所需功率的千分之几。没在用电的是 0。
    pub fn motor_share(&self, pos: BlockPos) -> u32 {
        self.motors.lock().get(&pos).map_or(0, |l| l.share)
    }

    /// 推进前按现在的电缆找好每台电动机接在哪。
    pub fn link_motors(&mut self) {
        let mut loads = self.motors.lock();
        for (pos, load) in loads.iter_mut() {
            let mut around = Face::ALL.iter();
            load.node = around.find_map(|&f| self.cable_node(pos.neighbor(f)));
            if load.node.is_none() {
                load.share = 0;
            }
        }
    }
}

/// 存下每台电动机正在要多少功率。
pub struct MotorsSave<'a> {
    /// 电动机所在的工厂。
    pub factory: &'a mut Factory,
}

impl Persist for MotorsSave<'_> {
    fn domain(&self) -> &'static str {
        MOTORS_DOMAIN
    }

    fn save_state(&self) -> Vec<u8> {
        let loads = self.factory.motors.lock();
        let entry = |(p, l): (&BlockPos, &Load)| {
            let mut w = Writer::new();
            (*p, w.u8(VERSION).u64(l.demand).u32(l.share).finish())
        };
        encode_entries(&loads.iter().map(entry).collect::<Vec<_>>())
    }

    fn load_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        for (pos, data) in decode_entries(bytes)? {
            let mut r = Reader::new(&data);
            if r.u8()? != VERSION {
                return Err("电动机用电的版本不认识".into());
            }
            self.factory.set_motor(pos, r.u64()?);
            let share = r.u32()?;
            if let Some(load) = self.factory.motors.lock().get_mut(&pos) {
                load.share = share.min(WHOLE as u32);
            }
        }
        Ok(())
    }
}
