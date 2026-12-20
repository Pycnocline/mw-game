//! 炉与冷却架的命令入口和按位置排列的摘要。
use super::*;

impl ThermalSite {
    /// 接受与加工系统一致的炉衬、批次和架上装卸命令。放置与拆除以地形为准。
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
                h.furnace.order(batches, target_deg)?;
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
                    } else {
                        f.blocked().map(|b| format!("{b:?}"))
                    },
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
