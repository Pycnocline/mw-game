//! 直插方块的存档：一行一项，物品按登记键。

use super::Inline;
use mw_world::{BlockPos, Coord};

impl Inline {
    /// 格子、设置与分配方块的轮次。
    pub fn save(&self, key: impl Fn(u32) -> String) -> Vec<u8> {
        let set = self.runs.read().unwrap_or_else(|e| e.into_inner());
        let mut out = String::new();
        for &pos in &self.cells {
            let at = format!("{} {} {}", pos.x, pos.y, pos.z);
            out.push_str(&format!("{at} at\n"));
            if let Some(cfg) = self.cfg.get(&pos) {
                // 按规则设的只存原文，读档后重新判定。
                if let Some(rule) = &cfg.rule {
                    out.push_str(&format!("{at} rule {rule}\n"));
                } else {
                    for &item in &cfg.allow {
                        out.push_str(&format!("{at} allow {}\n", key(item)));
                    }
                }
                for (&item, n) in &cfg.counts {
                    out.push_str(&format!("{at} count {} {n}\n", key(item)));
                }
                for share in &cfg.shares {
                    out.push_str(&format!("{at} share {share}\n"));
                }
            }
            if let Some((cursor, given)) = set.turns.get(&pos) {
                out.push_str(&format!("{at} turn {cursor} {given}\n"));
            }
        }
        out.into_bytes()
    }

    /// 读回 [`Inline::save`] 的内容，下一次重建时接上两端。
    pub fn load(&mut self, bytes: &[u8], id: impl Fn(&str) -> Option<u32>) -> Result<(), String> {
        let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
        self.cells.clear();
        self.cfg.clear();
        let mut turns = Vec::new();
        for line in text.lines() {
            let bad = || format!("直插方块存档行不认识：{line}");
            let mut words = line.split(' ');
            let mut num = || words.next().and_then(|w| w.parse::<Coord>().ok());
            let (Some(x), Some(y), Some(z)) = (num(), num(), num()) else {
                return Err(bad());
            };
            let pos = BlockPos::new(x, y, z);
            self.cells.insert(pos);
            let rest: Vec<&str> = words.collect();
            let item = |k: &str| id(k).ok_or_else(|| format!("未知物品 {k}"));
            match rest[..] {
                ["at"] => {}
                ["allow", k] => {
                    let item = item(k)?;
                    self.cfg.entry(pos).or_default().allow.push(item);
                }
                ["rule", ..] => {
                    self.cfg.entry(pos).or_default().rule = Some(rest[1..].join(" "));
                }
                ["count", k, n] => {
                    let (item, n) = (item(k)?, n.parse().map_err(|_| bad())?);
                    self.cfg.entry(pos).or_default().counts.insert(item, n);
                }
                ["share", n] => {
                    let n = n.parse().map_err(|_| bad())?;
                    self.cfg.entry(pos).or_default().shares.push(n);
                }
                ["turn", c, g] => turns.push((
                    pos,
                    (c.parse().map_err(|_| bad())?, g.parse().map_err(|_| bad())?),
                )),
                _ => return Err(bad()),
            }
        }
        let mut set = self.runs.write().unwrap_or_else(|e| e.into_inner());
        set.turns = turns.into_iter().collect();
        self.dirty = true;
        Ok(())
    }
}
