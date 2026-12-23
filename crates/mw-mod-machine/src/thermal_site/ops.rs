//! 炉与冷却架的命令入口和按位置排列的摘要。
use super::smelter_io::Ore;
use super::*;
use mw_machine::FurnaceBlock;

impl ThermalSite {
    /// 接受与加工系统一致的炉衬、批次和架上装卸命令。放置与拆除以地形为准。
    ///
    /// `FurnaceBricks` 与 `RackPut` 为受信宿主入口，只增加对应计数而不扣背包物品；
    /// 客户端接入窑体窗口后须由宿主在调用前扣除物品。
    pub fn command(&mut self, now: u64, bytes: &[u8]) -> Result<Vec<u8>, String> {
        let mut rows = self.loads.0.write().unwrap_or_else(|e| e.into_inner());
        match parse_cmd(bytes)? {
            MachineCmd::FurnaceBricks { pos, count } => {
                let f = &mut rows.get_mut(&pos).ok_or("没有熔炉")?.furnace;
                f.bricks().checked_add(count).ok_or("炉砖溢出")?;
                f.add_bricks(count);
                Ok(f.bricks().to_le_bytes().to_vec())
            }
            MachineCmd::FurnaceOrder {
                pos,
                batches,
                target_deg,
            } => {
                let h = rows.get_mut(&pos).ok_or("没有熔炉")?;
                if h.node.is_none() {
                    return Err("炉体未成形".into());
                }
                h.order(batches, target_deg)?;
                Ok(batches.to_le_bytes().to_vec())
            }
            MachineCmd::RackPut { pos, count } => {
                let rack = self.racks.get_mut(&pos).ok_or("没有冷却架")?;
                let n = count.min(u32::MAX - rack.cooled() - rack.cooling() as u32);
                Ok(rack.put(now, n).to_le_bytes().to_vec())
            }
            MachineCmd::RackTake(pos) => {
                let rack = self.racks.get_mut(&pos).ok_or("没有冷却架")?;
                Ok(rack.take(now).to_le_bytes().to_vec())
            }
            _ => Err("需要炉或架的操作".into()),
        }
    }

    /// 按位置排列的设备摘要。
    pub fn snapshot(&self) -> (Vec<FurnaceDiag>, Vec<RackDiag>) {
        let rows = self.loads.0.read().unwrap_or_else(|e| e.into_inner());
        let furnaces = rows
            .iter()
            .map(|(&pos, h)| {
                let f = &h.furnace;
                FurnaceDiag {
                    pos,
                    temp_deg: f.temp_deg(),
                    delivered: f.delivered(),
                    running: f.running(),
                    bricks: f.bricks(),
                    blocked: if h.node.is_none() {
                        Some("unformed".into())
                    } else if h.io.item_mode() && h.io.want > 0 && f.blocked().is_some() {
                        let why = if h.io.waiting_fluid() {
                            "WaitingFluid"
                        } else if h.io.waiting_exhaust() {
                            "ExhaustFull"
                        } else if f.blocked() == Some(FurnaceBlock::MissingBricks) {
                            "MissingBricks"
                        } else {
                            "WaitingItems"
                        };
                        Some(why.into())
                    } else {
                        f.blocked().map(|b| format!("{b:?}"))
                    },
                    queued: h.io.want,
                    loaded: h.io.loaded(),
                    energy_used: f.energy_used(),
                }
            })
            .collect();
        let racks = self
            .racks
            .iter()
            .map(|(&pos, r)| RackDiag {
                pos,
                cooling: r.cooling(),
                cooled: r.cooled(),
            })
            .collect();
        (furnaces, racks)
    }
}

impl ThermalSite {
    /// 绑定物品表：认出可入炉的矿石与对应热锭。没绑定时冶炼口不收发物品。
    pub fn bind_items(&mut self, items: &mw_items::ItemRegistry) {
        let ores: Vec<Ore> = mw_content::shard_items::SMELT_ORES
            .iter()
            .filter_map(|(o, h)| {
                Some(Ore {
                    ore: items.id(o)?.0,
                    hot: items.id(h)?.0,
                })
            })
            .collect();
        self.kinds = Kinds {
            ores: ores.into(),
            slag: items.id(mw_content::shard_items::SMELT_SLAG).map(|i| i.0),
            soot: items.id(mw_content::shard_items::SMELT_SOOT).map(|i| i.0),
            brick: items.id(mw_content::shard_items::SMELT_BRICK).map(|i| i.0),
            liners: mw_content::shard_items::LINERS
                .iter()
                .enumerate()
                .filter_map(|(i, k)| Some((items.id(k)?.0, i as u8 + 1)))
                .collect(),
            coolant: mw_content::chem_fluid_id("coolant"),
        };
    }

    /// 取走拆炉或去口时退还的货物，交给宿主落地。
    pub fn take_dropped(&mut self) -> Vec<Dropped> {
        std::mem::take(&mut self.spilled)
    }

    pub(super) fn spill(&mut self, pos: BlockPos, io: &mut Io) {
        let items = io.leftovers();
        if !items.is_empty() {
            self.spilled.push(Dropped {
                pos,
                items,
                fluids: Vec::new(),
            });
        }
    }
}

impl ThermalSite {
    /// 补接物料口的机器句柄：机器晚于结构出现时（读档、区块加载）要在推进前调用。
    pub fn relink(&mut self, factory: &Factory) {
        let mut rows = self.loads.0.write().unwrap_or_else(|e| e.into_inner());
        for ports in rows.values_mut().filter_map(|h| h.io.ports.as_mut()) {
            ports.relink(factory, &self.kinds);
        }
    }
}
