//! 面件的存档：一行一个件，物品按登记键存，换了物品表也不会错位。
//!
//! 行格式 `x y z 面 级别 方向 定量 键,键`，定量是 `-` 或 `模式:件数:物品键`，方向 `push` 或 `pull`。拍点不存档，读档后从
//! 下一个 250 毫秒边界重新起拍，结果只取决于游戏时间。

use super::{CoverCfg, Covers, MeterMode};
use mw_world::BlockPos;

impl Covers {
    /// 序列化全部面件；`key_of` 把物品编号换成登记键，查不到的物品丢掉。
    pub fn save(&self, key_of: impl Fn(u32) -> Option<String>) -> Vec<u8> {
        let mut out = String::new();
        for (&(p, face), c) in &self.cfg {
            let keys: Vec<String> = c.keys.iter().filter_map(|&k| key_of(k)).collect();
            let dir = if c.pull { "pull" } else { "push" };
            let meter = match c.meter.and_then(|(i, m)| key_of(i).map(|k| (k, m))) {
                Some((k, MeterMode::TopUp(n))) => format!("topup:{n}:{k}"),
                Some((k, MeterMode::Exact(n))) => format!("exact:{n}:{k}"),
                Some((k, MeterMode::Keep(n))) => format!("keep:{n}:{k}"),
                None if c.pump => "pump".to_owned(),
                None => "-".to_owned(),
            };
            out.push_str(&format!(
                "{} {} {} {face} {} {dir} {meter} {}\n",
                p.x,
                p.y,
                p.z,
                c.tier,
                keys.join(",")
            ));
        }
        out.into_bytes()
    }

    /// 读回全部面件，整体替换；有一行读不出就整体拒绝，保持原状。
    pub fn load(
        &mut self,
        bytes: &[u8],
        id_of: impl Fn(&str) -> Option<u32>,
    ) -> Result<(), String> {
        let text = std::str::from_utf8(bytes).map_err(|_| "面件存档不是文本".to_owned())?;
        let mut map = std::collections::BTreeMap::new();
        for line in text.lines().filter(|l| !l.is_empty()) {
            let bad = || format!("面件存档行读不出：{line}");
            let f: Vec<&str> = line.splitn(8, ' ').collect();
            if f.len() != 8 {
                return Err(bad());
            }
            let num = |i: usize| f[i].parse::<i32>().map_err(|_| bad());
            let pos = BlockPos::new(num(0)?, num(1)?, num(2)?);
            let face = u8::try_from(num(3)?).map_err(|_| bad())?;
            let tier = u8::try_from(num(4)?).map_err(|_| bad())?;
            let pull = match f[5] {
                "pull" => true,
                "push" => false,
                _ => return Err(bad()),
            };
            let pump = f[6] == "pump";
            let meter = match f[6] {
                "-" | "pump" => None,
                m => {
                    let mut p = m.splitn(3, ':');
                    let (kind, n, key) = (p.next(), p.next(), p.next());
                    let n: u32 = n.and_then(|n| n.parse().ok()).ok_or_else(bad)?;
                    let item = key.and_then(&id_of).ok_or_else(bad)?;
                    let mode = match kind {
                        Some("topup") => MeterMode::TopUp(n),
                        Some("exact") => MeterMode::Exact(n),
                        Some("keep") => MeterMode::Keep(n),
                        _ => return Err(bad()),
                    };
                    Some((item, mode))
                }
            };
            let keys = f[7]
                .split(',')
                .filter(|k| !k.is_empty())
                .filter_map(&id_of)
                .collect();
            let cfg = CoverCfg {
                tier,
                pull,
                keys,
                meter,
                pump,
            };
            Covers::check(face, &cfg).map_err(|_| bad())?;
            map.insert((pos, face), cfg);
        }
        self.cfg = map;
        self.dirty = true;
        self.fluid_dirty = true;
        Ok(())
    }
}
