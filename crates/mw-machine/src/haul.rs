//! 机器和电力设备搬家：方块换到别的位置时，库存、进度、储液和电量跟过去。
//!
//! 搬家不建也不拆机器。旧位置的内容先清空，再停放到新位置，等那里的方块出现时认领，
//! 和读档走同一条路，所以总数不会变。新位置的方块一直不交给工厂，内容就一直停放着：
//! 不推进、照常存档，之后还能再搬走。

use crate::entities::BlockEntities;
use crate::face_mode::FACE_STEPS;
use crate::factory::Factory;
use crate::inventory::Inventory;
use crate::machine::Machine;
use crate::power_blocks::Terminal;
use crate::state::MachineState;
use crate::Dropped;
use mw_world::{BlockId, BlockPos};
use std::collections::{BTreeMap, BTreeSet};

/// 一格从哪里搬到哪里。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Haul {
    pub from: BlockPos,
    pub to: BlockPos,
    /// 跟着转过几个直角，每个直角把 +x 转到 -z。
    pub turn: u8,
}

/// 按面的设置跟着转过 `turn` 个直角。
fn turned(faces: u16, turn: u8) -> u16 {
    let step = |[x, y, z]: [i32; 3]| [z, y, -x];
    (0..turn % 4).fold(faces, |faces, _| {
        FACE_STEPS.iter().enumerate().fold(0, |out, (old, &way)| {
            let new = FACE_STEPS.iter().position(|s| *s == step(way));
            let mode = (faces >> (2 * old)) & 3;
            out | mode << (2 * new.unwrap_or(old))
        })
    })
}

impl Machine {
    /// 交出全部内容和设置，自己变成刚放下的样子。
    fn vacate(&mut self) -> MachineState {
        let state = self.capture();
        self.input = Inventory::new(self.input.default_cap());
        self.output = Inventory::new(self.output.default_cap());
        self.batches = Default::default();
        self.order = None;
        self.reserved_out.fill(0);
        for tank in self.tanks_in.iter().chain(&self.tanks_out) {
            tank.write()
                .unwrap_or_else(|e| e.into_inner())
                .drain(u32::MAX);
        }
        state
    }
}

impl BlockEntities {
    /// 只占一格的机器。
    fn is_single(&self, block: BlockId) -> bool {
        self.is_machine(block) && !self.bodies.is_wide(block)
    }
}

impl MachineState {
    /// 拆掉这台停放着的机器会掉出什么，没做完的批次退回原料，与拆开着的机器相同。
    fn dismantle(self, pos: BlockPos) -> Dropped {
        let mut items: BTreeMap<_, u32> = BTreeMap::new();
        let held = self.input.iter().chain(&self.output);
        let held = held.map(|s| (s.item, s.count));
        let unfinished = self.batches.iter().flat_map(|b| b.inputs.iter().copied());
        for (item, n) in held.chain(unfinished) {
            *items.entry(item).or_default() += n;
        }
        let tanks = self.tanks_in.into_iter().chain(self.tanks_out);
        Dropped {
            pos,
            items: items.into_iter().filter(|&(_, n)| n > 0).collect(),
            fluids: tanks.flatten().filter(|&(_, n)| n > 0).collect(),
        }
    }
}

impl Factory {
    /// 这种方块能不能整个搬走再接着用：普通电缆、电池、烧物品的发电机，以及只占一格、不发电的机器。
    ///
    /// 要看周围环境的（光伏、风机、水轮）和要接管道的（烧流体的发电机）不算。
    pub fn can_haul(&self, block: BlockId) -> bool {
        if self.power.is_terminal(block) {
            return self.power.is_portable(block) && !self.machines.is_machine(block);
        }
        self.cables.is_cable(block) || self.machines.is_single(block)
    }

    /// 搬走以后，这种方块的内容和设置会不会全部保住。能不能接着运转另见 [`Self::can_haul`]。
    pub fn keeps_state(&self, block: BlockId) -> bool {
        self.machines.is_machine(block)
            || self.power.is_terminal(block)
            || self.power.is_controller(block)
            || self.cables.is_cable(block)
            || self.cables.is_diode(block)
    }

    /// 把这些位置上的内容搬到新位置停放。新位置的方块变化要在这之后交给工厂。
    ///
    /// 停放着还没被认领的内容也能接着搬。
    ///
    /// 调用前工厂要看过此前的全部方块变化，否则旧的变化会把停放的内容当成过期的丢掉。
    pub fn haul(&mut self, hauls: &[Haul]) {
        let mut machines = Vec::new();
        let mut energy = Vec::new();
        for h in hauls {
            // 先落实并行推进里还没写回的进度。
            let live = self.machines.at(h.from);
            let live = live.map(|id| self.plant.machine_mut(id).vacate());
            if let Some(mut state) = live.or_else(|| self.machines.unpark(h.from)) {
                state.faces = turned(state.faces, h.turn);
                machines.push((h.to, state));
            }
            let grid = self.plant.grid_mut();
            match self.power.terminal(h.from) {
                Some(&Terminal::Source(i, _)) => energy.push((h.to, grid.take_fuel(i))),
                Some(&Terminal::Store(i, _)) => {
                    energy.push((h.to, grid.stored(i)));
                    grid.set_stored(i, 0);
                }
                None => energy.extend(self.power.unpark(h.from).map(|e| (h.to, e))),
            }
            self.power.move_settings(h.from, h.to);
            self.cables.move_settings(h.from, h.to);
        }
        for (to, state) in machines {
            self.machines.park(to, state);
        }
        for (to, e) in energy {
            self.power.park(to, e);
        }
    }

    /// 停放着内容或手动设置、方块还没交给工厂的位置，也含正在用的开关和调节器。
    pub fn stowed(&self) -> BTreeSet<BlockPos> {
        let machines = self.machines.parked().map(|(pos, _)| *pos);
        let power = self.power.parked().map(|(pos, _)| *pos);
        let set = self.power.settings().chain(self.cables.settings());
        machines.chain(power).chain(set).collect()
    }

    /// 这一格有没有搬家时要带走的东西：机器、电力设备、停放的内容或手动设置。
    pub fn holds(&self, pos: BlockPos) -> bool {
        self.machines.at(pos).is_some()
            || self.machines.has_parked(pos)
            || self.power.terminal(pos).is_some()
            || self.power.has_parked(pos)
            || self.power.has_settings(pos)
            || self.cables.has_settings(pos)
    }

    /// 停放在 `pos` 的内容不要了：清掉电量和设置，返回机器里掉出来的东西。
    pub fn discard(&mut self, pos: BlockPos) -> Option<Dropped> {
        self.power.unpark(pos);
        self.power.forget_settings(pos);
        self.cables.forget_settings(pos);
        self.machines.unpark(pos).map(|state| state.dismantle(pos))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FaceMode;

    #[test]
    fn stowed_contents_can_move_on_before_any_block_claims_them() {
        let grid = mw_power::Grid::new(Default::default());
        let plant = crate::Plant::new(grid, Box::new(mw_power::GreedyAllocator));
        let mut f = Factory::new(plant);
        let [a, b, c] = [0, 9, 20].map(|x| BlockPos::new(x, 0, 0));
        f.power.park(a, 500);
        f.restore_controller(a, 3);
        f.cables.restore_open_switch(a);
        let go = |from, to| Haul { from, to, turn: 0 };
        f.haul(&[go(a, b)]);
        f.haul(&[go(b, c)]);
        assert_eq!(f.power.parked().collect::<Vec<_>>(), [(&c, &500)]);
        assert_eq!(f.power.controller_setting(c), 3);
        assert_eq!(f.cables.open_switches(), [c]);
        assert_eq!(f.discard(c), None);
        assert_eq!(f.power.parked().count(), 0);
        assert_eq!(f.power.controller_setting(c), 0);
        assert!(f.cables.open_switches().is_empty());
    }

    #[test]
    fn face_settings_turn_with_the_machine() {
        // 东面只进，上面只出。
        let faces = FaceMode::In as u16 | (FaceMode::Out as u16) << 4;
        let north = turned(faces, 1);
        assert_eq!(FaceMode::of(north, 5), FaceMode::In, "+x 转到 -z");
        assert_eq!(FaceMode::of(north, 2), FaceMode::Out, "上下不变");
        assert_eq!(FaceMode::of(north, 0), FaceMode::Both);
        assert_eq!(turned(faces, 4), faces);
        assert_eq!(turned(turned(faces, 3), 1), faces);
    }
}
