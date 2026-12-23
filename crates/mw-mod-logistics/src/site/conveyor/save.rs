//! 传送带与机械臂的存档：一行一格，物品按登记键，空位记 `-`。

use super::Conveyor;
use mw_logistics::conveyor::Cell;
use mw_world::{BlockPos, Coord};

impl Conveyor {
    /// 格子、朝向和带上的货。
    pub fn save(&self, key: impl Fn(u32) -> Option<String>) -> Vec<u8> {
        let set = self.read();
        let mut out = String::new();
        for (pos, cell) in &set.cells {
            let kind = match (cell.arm, cell.digs) {
                (true, true) => "quarry",
                (true, false) => "arm",
                _ => "belt",
            };
            let [dx, _, dz] = cell.dir;
            out.push_str(&format!("{} {} {} {kind} {dx} {dz}", pos.x, pos.y, pos.z));
            for slot in cell.slots {
                let name = slot.and_then(&key).unwrap_or_else(|| "-".into());
                out.push(' ');
                out.push_str(&name);
            }
            if cell.digs {
                out.push_str(&format!(" {}", cell.dug));
            }
            out.push('\n');
        }
        out.into_bytes()
    }

    /// 读回 [`Conveyor::save`] 的内容，下一次重建时接上两头。
    pub fn load(&mut self, bytes: &[u8], id: impl Fn(&str) -> Option<u32>) -> Result<(), String> {
        let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
        let mut cells = Vec::new();
        for line in text.lines() {
            let bad = || format!("传送带存档行不认识：{line}");
            let mut words: Vec<&str> = line.split(' ').collect();
            let dug = if words.get(3) == Some(&"quarry") {
                words.pop().and_then(|w| w.parse().ok()).ok_or_else(bad)?
            } else {
                0
            };
            let [x, y, z, kind, dx, dz, back, front] = words[..] else {
                return Err(bad());
            };
            let num = |w: &str| w.parse::<Coord>().map_err(|_| bad());
            let step = |w: &str| w.parse::<i32>().map_err(|_| bad());
            let item = |w: &str| match w {
                "-" => Ok(None),
                _ => id(w).map(Some).ok_or_else(|| format!("未知物品 {w}")),
            };
            let mut cell = Cell::new(kind != "belt", [step(dx)?, 0, step(dz)?]);
            (cell.digs, cell.dug) = (kind == "quarry", dug);
            cell.slots = [item(back)?, item(front)?];
            cells.push((BlockPos::new(num(x)?, num(y)?, num(z)?), cell));
        }
        self.write().cells = cells.into_iter().collect();
        self.dirty = true;
        Ok(())
    }
}
