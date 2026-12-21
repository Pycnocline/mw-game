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
        self.racks = racks;
        *self.loads.0.write().unwrap_or_else(|e| e.into_inner()) = rows;
        Ok(())
    }
}
