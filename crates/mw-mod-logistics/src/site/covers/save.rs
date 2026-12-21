//! 面件的存档：一行一个件，物品按登记键存，换了物品表也不会错位。
//!
//! 行格式 `x y z 面 级别 方向 键,键`，方向 `push` 或 `pull`。拍点不存档，读档后从
//! 下一个 250 毫秒边界重新起拍，结果只取决于游戏时间。

use super::{CoverCfg, Covers};
use mw_world::BlockPos;

impl Covers {
    /// 序列化全部面件；`key_of` 把物品编号换成登记键，查不到的物品丢掉。
    pub fn save(&self, key_of: impl Fn(u32) -> Option<String>) -> Vec<u8> {
        let mut out = String::new();
        for (&(p, face), c) in &self.cfg {
            let keys: Vec<String> = c.keys.iter().filter_map(|&k| key_of(k)).collect();
            let dir = if c.pull { "pull" } else { "push" };
            out.push_str(&format!(
                "{} {} {} {face} {} {dir} {}\n",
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
            let f: Vec<&str> = line.splitn(7, ' ').collect();
            if f.len() != 7 {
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
            let keys = f[6]
                .split(',')
                .filter(|k| !k.is_empty())
                .filter_map(&id_of)
                .collect();
            let cfg = CoverCfg { tier, pull, keys };
            Covers::check(face, &cfg).map_err(|_| bad())?;
            map.insert((pos, face), cfg);
        }
        self.cfg = map;
        self.dirty = true;
        Ok(())
    }
}
