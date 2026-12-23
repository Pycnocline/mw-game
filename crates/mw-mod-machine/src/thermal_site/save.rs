//! 沿用加工模块的炉架存档格式，接线端口从地形还原。
use super::*;
use crate::decode::decode;
use crate::encode::{encode, EncodedWorld, SavedFurnace, SavedRack};

impl ThermalSite {
    /// 记录炉温、炉衬、正在运行的熔炼批次和每个架位的剩余时间。
    pub fn save(&self, now_ms: u64) -> Vec<u8> {
        let rows = self.loads.0.read().unwrap_or_else(|e| e.into_inner());
        let furnaces: Vec<_> = rows
            .iter()
            .map(|(&pos, h)| SavedFurnace {
                pos,
                spec: h.spec,
                recipe: h.recipe,
                state: h.furnace.capture(),
            })
            .collect();
        let racks: Vec<_> = self
            .racks
            .iter()
            .map(|(&pos, r)| SavedRack {
                pos,
                slots: SLOTS,
                cool_ms: COOL_MS,
                state: r.capture(),
            })
            .collect();
        encode(EncodedWorld {
            now_ms,
            power_supply: 0,
            ext: None,
            formed: 0,
            tracked: 0,
            machines: &[],
            furnaces: &furnaces,
            racks: &racks,
        })
    }

    /// 在世界接线重建前，旧的瞬时功率授权不能继续使用。
    pub fn load(&mut self, bytes: &[u8], now: u64) -> Result<(), String> {
        let data = decode(bytes)?;
        if data.now_ms != now || !data.machines.is_empty() {
            return Err("炉架存档与宿主不匹配".into());
        }
        let mut rows = BTreeMap::new();
        for mut f in data.furnaces {
            let kiln = f.spec.heat_power == SPEC.heat_power
                && f.spec.stations == SPEC.stations
                && f.recipe == RECIPE;
            let tier = super::smelter::valid_saved(&f.spec, &f.recipe);
            if rows.contains_key(&f.pos)
                || f.state.anchor != now
                || f.state.runs.len() > f.spec.stations
                || !(kiln || tier.is_some())
            {
                return Err("无效的炉状态".into());
            }
            f.state.held_heat = false;
            f.state.held_hold = false;
            f.state.held_runs.clear();
            let (spec, recipe) = match tier {
                Some(t) if !kiln => (super::smelter::spec(t, f.spec.stations), f.recipe),
                _ => (SPEC, RECIPE),
            };
            let mut furnace = Furnace::new(spec, recipe);
            furnace.restore(f.state);
            rows.insert(
                f.pos,
                Heater {
                    furnace,
                    spec,
                    recipe,
                    terminal: None,
                    node: None,
                    io: Default::default(),
                    lit_until: 0,
                },
            );
        }
        let mut racks = BTreeMap::new();
        for r in data.racks {
            if r.state.now != now
                || r.slots != SLOTS
                || r.cool_ms != COOL_MS
                || rows.contains_key(&r.pos)
                || racks.contains_key(&r.pos)
                || r.state.cooled > u32::MAX - r.state.left.len() as u32
                || r.state.left.iter().any(|&x| x == 0 || x > COOL_MS)
            {
                return Err("无效的冷却架状态".into());
            }
            let mut rack = CoolingRack::new(SLOTS, COOL_MS);
            rack.restore(r.state);
            racks.insert(r.pos, rack);
        }
        let mut needs_check = BTreeSet::new();
        needs_check.extend(rows.keys().copied());
        needs_check.extend(racks.keys().copied());
        self.racks = racks;
        self.needs_check = needs_check;
        *self.loads.0.write().unwrap_or_else(|e| e.into_inner()) = rows;
        Ok(())
    }

    /// 读档后对照已载入地形核验炉与冷却架；位置上已不是对应方块的残留行立即移除。
    /// 尚未载入的区块保留在待核验集合中，等区块载入后再校验。
    pub fn validate_loaded(&mut self, factory: &Factory, world: &dyn BlockAccess) {
        self.reconcile(factory, world);
    }

    pub(super) fn reconcile(&mut self, factory: &Factory, world: &dyn BlockAccess) {
        let mut checked = Vec::new();
        let mut stale_furnaces = Vec::new();
        let mut stale_racks = Vec::new();
        {
            let rows = self.loads.0.read().unwrap_or_else(|e| e.into_inner());
            for &pos in &self.needs_check {
                let Some(block) = world.block(pos).map(|b| factory.base_block(b)) else {
                    continue;
                };
                checked.push(pos);
                let is_furnace = Some(block) == self.furnace
                    || Some(block) == self.controller
                    || self.smelters.is_controller(block);
                if rows.contains_key(&pos) && !is_furnace {
                    stale_furnaces.push(pos);
                }
                if self.racks.contains_key(&pos) && Some(block) != self.rack {
                    stale_racks.push(pos);
                }
            }
        }
        for pos in checked {
            self.needs_check.remove(&pos);
        }
        for pos in stale_racks {
            self.racks.remove(&pos);
        }
        for pos in stale_furnaces {
            let gone = self
                .loads
                .0
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&pos);
            if let Some(mut h) = gone {
                self.spill(pos, &mut h.io);
            }
        }
    }
}
