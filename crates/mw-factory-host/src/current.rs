//! 载具用电：电动机按操作杆从车上的电网取电，充电口面对面时把两边的电网接通。
//!
//! 哪些口对上、各台电动机要出几成力由 `mw-fleet` 给出，这里换成工厂的改动。改动要不要记日志由宿主
//! 决定：服务端先记再改，重放时照样改一遍，用掉的电才一致。

use crate::FactoryState;
use mw_machine::{BusBlock, Factory};
use mw_world::{BlockPos, BlockRegistry};
use std::collections::{BTreeMap, BTreeSet};

/// 一台电动机全力时每秒用多少电，正好是一只一档电池的额定输出（待平衡）。
pub const MOTOR_DRAW: u64 = 30;
/// 充电口的方块名，朝北；另外三个朝向带后缀。
pub const DOCK_POWER: &str = "base:dock_power";

/// 对载具用电的一次改动。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Current {
    /// 两个充电口对上了。
    Meet(BlockPos, BlockPos),
    /// 这个充电口和它对着的分开了。
    Part(BlockPos),
    /// 电动机每秒要多少电，0 是不用了。
    Motor(BlockPos, u64),
}

/// 方块名对应的充电口朝哪边；不是充电口返回 `None`。
#[must_use]
pub fn charge_port(name: &str) -> Option<[i32; 3]> {
    Some(match name.strip_prefix(DOCK_POWER)? {
        "" => [0, 0, -1],
        ":east" => [1, 0, 0],
        ":south" => [0, 0, 1],
        ":west" => [-1, 0, 0],
        _ => return None,
    })
}

/// 登记世界里有的充电口。
pub(crate) fn register_charge_ports(factory: &mut Factory, registry: &dyn BlockRegistry) {
    for way in ["", ":east", ":south", ":west"] {
        if let Some(id) = registry.lookup(&format!("{DOCK_POWER}{way}")) {
            factory.register_bus_block(id, BusBlock::Dock);
        }
    }
}

impl FactoryState {
    /// 全部充电口的位置，载具上的用口袋坐标。
    #[must_use]
    pub fn charge_ports(&self) -> Vec<BlockPos> {
        self.industry.shop.factory.cables.dock_ports()
    }

    /// 和现在的状况比，要改哪些。`met` 是此刻对上的充电口，`motors` 是正在出力的电动机和千分之几的力。
    #[must_use]
    pub fn current_changes(
        &self,
        met: &[(BlockPos, BlockPos)],
        motors: &[(BlockPos, u32)],
    ) -> Vec<Current> {
        let factory = &self.industry.shop.factory;
        let sorted = |&(a, b): &(BlockPos, BlockPos)| if a < b { (a, b) } else { (b, a) };
        let met: BTreeSet<_> = met.iter().map(sorted).collect();
        let was: BTreeSet<_> = factory.cables.dock_pairs().into_iter().collect();
        let mut out: Vec<Current> = was.difference(&met).map(|p| Current::Part(p.0)).collect();
        out.extend(met.difference(&was).map(|p| Current::Meet(p.0, p.1)));
        let draw = |&(at, effort): &(BlockPos, u32)| {
            let need = MOTOR_DRAW * u64::from(effort.min(1000));
            (at, need.div_ceil(1000))
        };
        let want: BTreeMap<_, _> = motors.iter().map(draw).collect();
        let had = factory.motors();
        let off = had.keys().filter(|at| !want.contains_key(at));
        out.extend(off.map(|at| Current::Motor(*at, 0)));
        let new = want.iter().filter(|(at, need)| had.get(at) != Some(need));
        out.extend(new.map(|(at, need)| Current::Motor(*at, *need)));
        out
    }

    /// 照清单改。
    pub fn apply_current(&mut self, changes: &[Current]) {
        let factory = &mut self.industry.shop.factory;
        let (mut parted, mut met) = (Vec::new(), Vec::new());
        for change in changes {
            match *change {
                Current::Part(a) => parted.push(a),
                Current::Meet(a, b) => met.push((a, b)),
                Current::Motor(at, need) => factory.set_motor(at, need),
            }
        }
        factory.switch_docks(&parted, &met);
    }

    /// 这台电动机最近分到所需电量的千分之几。
    #[must_use]
    pub fn motor_share(&self, at: BlockPos) -> u32 {
        self.industry.shop.factory.motor_share(at)
    }
}
