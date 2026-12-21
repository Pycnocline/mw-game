//! 蜂箱所处的场地：气候带、近旁方块与接入的储罐流体，由命令设定，供突变条件判定。
//! 暂以命令设定；联机与单机的窗口接线按后续步骤把真实世界读数填进来。
use mw_genome::{Climate, SiteView};
use std::collections::{BTreeMap, BTreeSet};

/// 蜂箱场地。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site {
    /// 气候带。
    pub climate: Climate,
    /// 近旁（突变检查半径内）出现的方块。
    pub near: BTreeSet<String>,
    /// 接入储罐的流体，微份。
    pub tank: BTreeMap<String, u32>,
}

impl Default for Site {
    fn default() -> Self {
        Self {
            climate: Climate { temp: 2, humid: 1 },
            near: BTreeSet::new(),
            tank: BTreeMap::new(),
        }
    }
}

impl SiteView for Site {
    fn climate(&self) -> Climate {
        self.climate
    }
    fn block_within(&self, block: &str, _: u8) -> bool {
        self.near.contains(block)
    }
    fn fluid_micro(&self, fluid: &str) -> u32 {
        self.tank.get(fluid).copied().unwrap_or(0)
    }
    fn region(&self) -> &str {
        "plain"
    }
}

impl Site {
    /// 处理 `site climate 温度 湿度`、`site near 方块`、`site clear` 与 `tank 流体 微份`；不属于场地的命令返回 `Ok(false)`。
    pub(crate) fn apply(&mut self, args: &[&str]) -> Result<bool, String> {
        match args {
            ["site", "climate", t, h] => {
                let (temp, humid): (u8, u8) = (
                    t.parse().map_err(|_| "无效温度")?,
                    h.parse().map_err(|_| "无效湿度")?,
                );
                if temp > 4 || humid > 2 {
                    return Err("气候带越界".into());
                }
                self.climate = Climate { temp, humid };
            }
            ["site", "near", block] if mw_runtime::valid_id(block) => {
                self.near.insert((*block).into());
            }
            ["site", "clear"] => {
                self.near.clear();
                self.tank.clear();
            }
            ["tank", fluid, n] if mw_runtime::valid_id(fluid) => {
                let n: u32 = n.parse().map_err(|_| "无效数量")?;
                if n == 0 {
                    self.tank.remove(*fluid);
                } else {
                    self.tank.insert((*fluid).into(), n);
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
    /// 扣除突变消耗的流体。
    pub(crate) fn consume(&mut self, used: &[(String, u32)]) {
        for (name, n) in used {
            if let Some(have) = self.tank.get_mut(name) {
                *have = have.saturating_sub(*n);
                if *have == 0 {
                    self.tank.remove(name);
                }
            }
        }
    }
    /// 写入场地段。
    pub fn encode(&self, e: &mut mw_genome::Enc) {
        e.u8(self.climate.temp).u8(self.climate.humid);
        e.u32(self.near.len() as u32);
        for b in &self.near {
            e.str(b);
        }
        e.u32(self.tank.len() as u32);
        for (f, n) in &self.tank {
            e.str(f).u32(*n);
        }
    }
    /// 读取场地段。
    pub fn decode(d: &mut mw_genome::Dec<'_>) -> Result<Self, String> {
        let (temp, humid) = (d.u8()?, d.u8()?);
        if temp > 4 || humid > 2 {
            return Err("场地气候错误".into());
        }
        let mut s = Self {
            climate: Climate { temp, humid },
            ..Self::default()
        };
        for _ in 0..d.u32()? {
            let b = d.str()?;
            if !mw_runtime::valid_id(b) {
                return Err("场地方块错误".into());
            }
            s.near.insert(b.into());
        }
        for _ in 0..d.u32()? {
            let f = d.str()?;
            let n = d.u32()?;
            if !mw_runtime::valid_id(f) || n == 0 || s.tank.insert(f.into(), n).is_some() {
                return Err("场地储罐错误".into());
            }
        }
        Ok(s)
    }
}
