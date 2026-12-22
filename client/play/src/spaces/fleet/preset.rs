//! 现成的几辆载具：给玩家照着学，也给截图和演示用。车头一律朝北（-z）。
use crate::game::VoxelGame;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, AIR};
use std::collections::BTreeMap;

/// 有哪几种。
pub const PRESETS: [&str; 4] = ["car", "airship", "boat", "plane"];

const PLANK: &str = "planks";
const IRON: &str = "iron_block";
const TRIM: &str = "copper_block";
const GLASS: &str = "glass";
const CLOTH: &str = "vehicle_envelope";
const ENGINE: &str = "vehicle_engine";
const WHEEL: &str = "vehicle_wheel";
const BLADE: &str = "vehicle_propeller";
const WING: &str = "vehicle_wing";
const FIN: &str = "vehicle_fin";
const CORE: &str = "vehicle_core";

type Cell = [i32; 3];

#[derive(Default)]
struct Plan(BTreeMap<Cell, &'static str>);

impl Plan {
    fn put(&mut self, at: Cell, what: &'static str) {
        self.0.insert(at, what);
    }

    fn fill(&mut self, lo: Cell, hi: Cell, what: &'static str) {
        for x in lo[0]..=hi[0] {
            for y in lo[1]..=hi[1] {
                for z in lo[2]..=hi[2] {
                    self.put([x, y, z], what);
                }
            }
        }
    }

    /// 左右各一份。
    fn both(&mut self, lo: Cell, hi: Cell, what: &'static str) {
        self.fill(lo, hi, what);
        self.fill([-hi[0], lo[1], lo[2]], [-lo[0], hi[1], hi[2]], what);
    }
}

/// 轮子挂在车厢两侧。
fn car() -> Plan {
    let mut p = Plan::default();
    p.fill([-2, 1, -5], [2, 1, 5], IRON);
    p.fill([-1, 1, -3], [1, 1, 4], PLANK);
    for z in [-4, 4] {
        p.both([3, 1, z], [3, 1, z], IRON);
        p.both([3, 0, z], [3, 0, z], WHEEL);
    }
    p.fill([-2, 2, -5], [2, 2, -3], TRIM);
    p.fill([-1, 2, -4], [1, 2, -4], ENGINE);
    p.fill([-1, 2, -2], [1, 2, -2], TRIM);
    p.fill([-1, 3, -2], [1, 4, -2], GLASS);
    for z in [-2, 2] {
        p.both([2, 2, z], [2, 4, z], TRIM);
    }
    p.fill([-2, 5, -2], [2, 5, 2], TRIM);
    p.both([2, 2, 3], [2, 2, 5], PLANK);
    p.fill([-1, 2, 5], [1, 2, 5], PLANK);
    p.put([0, 2, 0], CORE);
    p
}

/// 椭球气囊，下面吊舱。
fn airship() -> Plan {
    let mut p = Plan::default();
    let inside = |[x, y, z]: Cell| {
        let q = [x as f32 / 5.6, (y - 11) as f32 / 4.6, z as f32 / 12.6];
        q.iter().map(|v| v * v).sum::<f32>() < 1.0
    };
    let skin = |c: Cell| {
        let beside = |i: usize, d: i32| {
            let mut n = c;
            n[i] += d;
            n
        };
        inside(c) && (0..3).any(|i| !inside(beside(i, 1)) || !inside(beside(i, -1)))
    };
    // 立柱只到气囊外皮。
    for z in [-6, 0, 6] {
        p.both([3, 3, z], [3, 8, z], PLANK);
    }
    for x in -6..=6 {
        for y in 5..=17 {
            for z in -13..=13 {
                let c = [x, y, z];
                if skin(c) {
                    p.put(c, CLOTH);
                } else if inside(c) {
                    p.0.remove(&c);
                }
            }
        }
    }
    p.fill([-3, 1, -7], [3, 1, 7], PLANK);
    p.both([3, 2, -6], [3, 2, 6], PLANK);
    p.fill([-2, 2, -7], [2, 2, -7], PLANK);
    p.fill([-2, 2, 7], [2, 2, 7], PLANK);
    p.put([0, 2, -5], CORE);
    p.put([0, 2, -3], ENGINE);
    p.put([0, 2, 1], "vehicle_burner");
    p.put([0, 2, 4], "vehicle_gyro");
    p.both([2, 2, 3], [2, 2, 3], ENGINE);
    p.both([2, 2, 8], [2, 2, 8], BLADE);
    for z in 11..=15 {
        for y in 11..=16 {
            if !inside([0, y, z]) && y - 11 <= z - 9 {
                p.put([0, y, z], FIN);
            }
        }
        for x in 1..=5 {
            if z < 15 && !inside([x, 11, z]) && x <= z - 9 {
                p.both([x, 11, z], [x, 11, z], WING);
            }
        }
    }
    p
}

/// 敞口船壳，船尾水下的螺旋桨和舵。
fn boat() -> Plan {
    let mut p = Plan::default();
    for z in -8i32..=7 {
        let wide = (z + 8).min(3);
        for x in -wide..=wide {
            let x: i32 = x;
            let edge = x.abs() == wide || z == 7;
            p.fill([x, 0, z], [x, if edge { 2 } else { 0 }, z], PLANK);
        }
    }
    for z in [0, 4] {
        p.both([2, 1, z], [2, 4, z], PLANK);
    }
    p.fill([-2, 5, 0], [2, 5, 4], TRIM);
    p.fill([-1, 1, 5], [1, 1, 6], ENGINE);
    p.fill([-2, 0, -2], [2, 0, 3], IRON);
    p.put([0, 0, 8], BLADE);
    p.put([0, 1, 8], PLANK);
    p.fill([0, 0, 9], [0, 1, 9], FIN);
    p.put([0, 1, 2], CORE);
    p
}

/// 双翼飞机，三点起落架。
fn plane() -> Plan {
    let mut p = Plan::default();
    p.fill([-1, 1, -5], [1, 1, 2], PLANK);
    p.fill([-1, 2, -5], [1, 2, -3], TRIM);
    p.fill([0, 2, -4], [0, 2, -3], ENGINE);
    p.put([0, 2, -6], BLADE);
    p.put([0, 1, -6], PLANK);
    p.both([1, 2, -2], [1, 2, 2], TRIM);
    p.put([0, 2, 2], TRIM);
    p.put([0, 3, -3], GLASS);
    p.fill([0, 2, 3], [0, 2, 9], PLANK);
    p.put([0, 2, 4], "vehicle_gyro");
    p.fill([0, 1, 3], [0, 1, 4], PLANK);
    p.both([2, 1, -3], [9, 1, -1], WING);
    p.fill([-9, 5, -3], [9, 5, -1], WING);
    for x in [2, 6] {
        for z in [-3, -1] {
            p.both([x, 2, z], [x, 4, z], PLANK);
        }
    }
    p.both([1, 2, 8], [3, 2, 9], WING);
    p.fill([0, 3, 8], [0, 5, 9], FIN);
    p.both([2, 1, 0], [2, 1, 0], PLANK);
    p.both([2, 0, 0], [2, 0, 0], WHEEL);
    p.put([0, 0, -5], WHEEL);
    p.put([0, 2, 0], CORE);
    p
}

impl VoxelGame {
    /// 在 `at` 上方搭一辆现成的载具，返回核心的位置。地方不够或没有这一种时返回原因。
    pub fn build_vehicle(&mut self, what: &str, at: BlockPos) -> Result<BlockPos, String> {
        let plan = match what {
            "car" => car(),
            "airship" => airship(),
            "boat" => boat(),
            "plane" => plane(),
            _ => return Err(crate::i18n::tr("play.vehicle.unknown")),
        };
        if self.remote_life.is_some() {
            return Err(crate::i18n::tr("play.vehicle.offline"));
        }
        let place = |c: Cell| at.offset(c);
        let world = self.dim.streamer.world();
        let clear = |b: BlockId| super::free(&*self.registry, b);
        if !plan
            .0
            .keys()
            .all(|c| world.block(place(*c)).is_some_and(clear))
        {
            return Err(crate::i18n::tr("play.vehicle.no_room"));
        }
        let mut core = at;
        for (c, name) in plan.0 {
            let id = self.registry.lookup(&format!("base:{name}"));
            // 正面朝南，人从后面看着车头。
            let id = id.map(|id| self.registry.variant(id, 2).unwrap_or(id));
            self.set_block(place(c), id.unwrap_or(AIR));
            if name == CORE {
                core = place(c);
            }
        }
        Ok(core)
    }
}
