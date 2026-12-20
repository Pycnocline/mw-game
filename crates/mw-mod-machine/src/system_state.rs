//! 加工机器系统快照生成、存档编码与状态恢复。

use crate::decode::{decode, default_port};
use crate::encode::{encode, EncodedWorld, SavedFurnace, SavedMachine, SavedRack};
use crate::system::{FurnaceEntry, MachineEntry, MachineSystem, RackEntry};
use crate::types::{
    format_furnace_block, status_diag, FurnaceDiag, MachineDiag, MachineSnapshot, RackDiag,
};
use mw_machine::{CoolingRack, Furnace, FurnaceHandle, Inventory, Machine, MachineView};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

impl MachineSystem {
    pub(crate) fn build_snapshot(&self) -> MachineSnapshot {
        let mut out = MachineSnapshot::default();
        self.fill_snapshot(&mut out);
        out
    }

    /// 原地重写快照，复用三张诊断表的缓冲。结果与 [Self::build_snapshot] 逐字段相同。
    pub(crate) fn fill_snapshot(&self, out: &mut MachineSnapshot) {
        let (power_available, power_granted) = self
            .external_power
            .unwrap_or((self.power_supply, self.power_supply));
        let mut total_energy = 0u64;
        // 单机保留原有交期证明。多机且库存完整时直接读连续快照。
        let overview = self
            .plant
            .production_overview()
            .filter(|_| self.machines.len() > 1);
        out.machines.clear();
        out.machines
            .extend(self.machines.iter().map(|(&pos, entry)| {
                if let Some(view) = overview {
                    let row = view.rows[entry.id];
                    let running = entry.id < view.running;
                    let status = if running {
                        mw_machine::Status::Running
                    } else {
                        mw_machine::Status::Paused(mw_power::Wait::SourceShort)
                    };
                    let (blocked, wait) = status_diag(status);
                    total_energy += row.energy_used;
                    return MachineDiag {
                        pos,
                        tier: entry.tier,
                        running_batches: usize::from(running),
                        progress_ms: running.then_some(view.progress_ms),
                        eta_ms: None,
                        remaining_batches: row.remaining_batches,
                        energy_used: row.energy_used,
                        blocked,
                        wait,
                        input_total: u64::from(row.input),
                        output_total: u64::from(row.output),
                    };
                }
                let m = self.plant.machine(entry.id);
                let (blocked, wait) = status_diag(m.status());
                let energy = m.energy_used();
                total_energy += energy;
                let batches = m.batches();
                MachineDiag {
                    pos,
                    tier: m.tier(),
                    running_batches: batches.len(),
                    progress_ms: batches.first().map(|b| b.progress_ms),
                    eta_ms: self.single_eta(&m),
                    remaining_batches: m.remaining_batches(),
                    energy_used: energy,
                    blocked,
                    wait,
                    input_total: m.input.items().into_iter().map(|(_, n)| u64::from(n)).sum(),
                    output_total: m
                        .output
                        .items()
                        .into_iter()
                        .map(|(_, n)| u64::from(n))
                        .sum(),
                }
            }));
        out.furnaces.clear();
        out.furnaces
            .extend(self.furnaces.iter().map(|(&pos, entry)| {
                let f = entry.handle.0.read().unwrap_or_else(|e| e.into_inner());
                let energy = f.energy_used();
                total_energy += energy;
                FurnaceDiag {
                    pos,
                    temp_deg: f.temp_deg(),
                    delivered: f.delivered(),
                    running: f.running(),
                    bricks: f.bricks(),
                    blocked: f.blocked().map(format_furnace_block),
                    energy_used: energy,
                    queued: 0,
                    loaded: 0,
                }
            }));
        out.racks.clear();
        out.racks
            .extend(self.racks.iter().map(|(&pos, entry)| RackDiag {
                pos,
                cooling: entry.rack.cooling(),
                cooled: entry.rack.cooled(),
            }));
        out.now_ms = self.now_ms;
        out.power_available = power_available;
        out.power_granted = power_granted;
        out.structures_formed = self.structures_formed;
        out.structures_tracked = self.structures_tracked;
        out.total_energy = total_energy;
    }

    pub(crate) fn encode_state(&self) -> Vec<u8> {
        // 工厂依次给运行中的批次、外部负载、待开工批次分配功率，同类按接入顺序。
        // 沿用 v1 记录格式，用记录顺序保留这个优先级，读旧档仍按档内顺序重建。
        let mut machines: Vec<_> = self.machines.iter().collect();
        machines.sort_unstable_by_key(|(_, e)| e.id);
        let machines: Vec<SavedMachine> = machines
            .into_iter()
            .map(|(&pos, entry)| SavedMachine {
                pos,
                tier: entry.tier,
                slots: entry.slots,
                cap: entry.cap,
                state: self.plant.machine_state(entry.id),
            })
            .collect();
        let mut furnaces: Vec<_> = self.furnaces.iter().collect();
        furnaces.sort_unstable_by_key(|(_, e)| e.id);
        let furnaces: Vec<SavedFurnace> = furnaces
            .into_iter()
            .map(|(&pos, entry)| SavedFurnace {
                pos,
                spec: entry.spec,
                recipe: entry.recipe,
                state: entry
                    .handle
                    .0
                    .read()
                    .unwrap_or_else(|e| e.into_inner())
                    .capture(),
            })
            .collect();
        let racks: Vec<SavedRack> = self
            .racks
            .iter()
            .map(|(&pos, entry)| SavedRack {
                pos,
                slots: entry.slots,
                cool_ms: entry.cool_ms,
                state: entry.rack.capture(),
            })
            .collect();
        encode(EncodedWorld {
            now_ms: self.now_ms,
            power_supply: self.power_supply,
            ext: self.external_power,
            formed: self.structures_formed,
            tracked: self.structures_tracked,
            machines: &machines,
            furnaces: &furnaces,
            racks: &racks,
        })
    }

    pub(crate) fn decode_state(&self, bytes: &[u8]) -> Result<Self, String> {
        let d = decode(bytes)?;
        let mut cells = std::collections::BTreeSet::new();
        if !d
            .machines
            .iter()
            .map(|e| e.pos)
            .chain(d.furnaces.iter().map(|e| e.pos))
            .chain(d.racks.iter().map(|e| e.pos))
            .all(|p| cells.insert(p))
        {
            return Err("设备在存档中重叠".into());
        }
        let initial_watts = d.ext_granted.unwrap_or(d.power_supply);
        let mut plant = Self::rebuild_plant(self.strategy, initial_watts, d.now_ms);
        let mut machines = BTreeMap::new();
        for sm in d.machines {
            let mut port = default_port();
            port.node = usize::from(sm.tier);
            port.tier = sm.tier;
            let mut mach = Machine::new(
                sm.tier,
                sm.slots,
                port,
                Inventory::new(sm.cap),
                Inventory::new(sm.cap),
            );
            mach.restore(sm.state);
            let id = plant.add_machine(mach);
            machines.insert(
                sm.pos,
                MachineEntry {
                    id,
                    tier: sm.tier,
                    slots: sm.slots,
                    cap: sm.cap,
                },
            );
        }
        let mut furnaces = BTreeMap::new();
        for sf in d.furnaces {
            let mut furnace = Furnace::new(sf.spec, sf.recipe);
            furnace.restore(sf.state);
            let handle = FurnaceHandle(Arc::new(RwLock::new(furnace)));
            let id = plant.add_client(Box::new(handle.clone()));
            furnaces.insert(
                sf.pos,
                FurnaceEntry {
                    id,
                    handle,
                    spec: sf.spec,
                    recipe: sf.recipe,
                },
            );
        }
        let mut racks = BTreeMap::new();
        for sr in d.racks {
            let mut rack = CoolingRack::new(sr.slots, sr.cool_ms);
            rack.restore(sr.state);
            racks.insert(
                sr.pos,
                RackEntry {
                    rack,
                    slots: sr.slots,
                    cool_ms: sr.cool_ms,
                },
            );
        }
        Ok(Self {
            strategy: self.strategy,
            recipes: self.recipes.clone(),
            plant,
            circuit: Default::default(),
            machines,
            furnaces,
            racks,
            now_ms: d.now_ms,
            physical: self.physical.map(|_| d.now_ms),
            power_supply: d.power_supply,
            external_power: d.ext_avail.zip(d.ext_granted),
            structures_formed: d.formed,
            structures_tracked: d.tracked,
        })
    }
}
