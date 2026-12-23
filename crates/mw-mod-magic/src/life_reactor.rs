//! 生质反应釜站点：有机废料逐份转成生质，存在釜里，贴着的生质祭坛核心自己来取。不用电。
//!
//! 每份 20 毫升取自 `mw-rites::convert_waste_ml`。每秒一份和釜容量规则没有给出，暂定，待平衡。
//!
//! 站点命令：`store organic_waste 件数`、`drain life_essence 毫升`。
//! 拆除回执 `items:organic_waste*件数;ml=毫升`。

use mw_rites::magic_life_essence_altar::convert_waste_ml;
use mw_runtime::sites::supply_link::Supplies;
use mw_runtime::sites::world_link::Stocked;
use mw_runtime::sites::{parse, Site};
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const REACTOR_ID: &str = "base:life_reactor_site";
/// 邻格取生质时用的种类名。
pub(crate) const LIFE_KIND: &str = "life_essence";
const WASTE: &str = "organic_waste";
/// 每份废料耗时。
const UNIT_MS: u64 = 1_000;
/// 釜里最多排多少份废料。
const WASTE_CAP: u32 = 64;
/// 釜里最多存多少毫升。
const TANK_ML: u32 = 2_000;
const VERSION: u8 = 1;

/// 反应釜的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReactorView {
    /// 排队的废料份数。
    pub waste: u32,
    /// 存着的生质毫升数。
    pub ml: u32,
}

impl Supplies for ReactorView {
    fn supply(&self, kind: &str) -> u32 {
        if kind == LIFE_KIND {
            self.ml
        } else {
            0
        }
    }
}

impl Stocked for ReactorView {
    /// 产物是液体，不进出货盘。
    fn stock(&self) -> Vec<(String, u64)> {
        Vec::new()
    }

    fn accepts(&self, item: &str) -> u64 {
        if item == WASTE {
            u64::from(WASTE_CAP - self.waste)
        } else {
            0
        }
    }
}

/// 一座生质反应釜。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LifeReactor {
    waste: u32,
    ml: u32,
    /// 手上这一份已经转了多久。
    done_ms: u64,
}

impl LifeReactor {
    fn working(&self) -> bool {
        self.waste > 0 && self.ml + convert_waste_ml(1) <= TANK_ML
    }
}

impl Site for LifeReactor {
    const ID: &'static str = REACTOR_ID;
    type View = ReactorView;

    fn place(args: &[&str]) -> Result<Self, String> {
        if !args.is_empty() {
            return Err("放置不带参数".into());
        }
        Ok(Self::default())
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("store", [item, n]) => {
                let n: u32 = parse(n)?;
                if n == 0 || u64::from(n) > self.view().accepts(item) {
                    return Err("反应釜只收有机废料，或已经满了".into());
                }
                self.waste += n;
                Ok(Vec::new())
            }
            ("drain", [kind, n]) if *kind == LIFE_KIND => {
                let got = self.ml.min(parse(n)?);
                self.ml -= got;
                Ok(format!("{LIFE_KIND}={got}").into_bytes())
            }
            _ => Err("不认识的操作或参数".into()),
        }
    }

    fn dismantle(&mut self, _: Option<u64>) -> Result<Vec<u8>, String> {
        Ok(format!("items:{WASTE}*{};ml={}", self.waste, self.ml).into_bytes())
    }

    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        self.working()
            .then(|| NonZeroU64::new(UNIT_MS - self.done_ms))
            .flatten()
    }

    fn advance(&mut self, from: u64, to: u64, _: u64) -> bool {
        let mut left = to - from;
        let mut changed = false;
        while self.working() && left > 0 {
            let step = left.min(UNIT_MS - self.done_ms);
            self.done_ms += step;
            left -= step;
            if self.done_ms == UNIT_MS {
                self.done_ms = 0;
                self.waste -= 1;
                self.ml += convert_waste_ml(1);
                changed = true;
            }
        }
        changed
    }

    fn view(&self) -> ReactorView {
        ReactorView {
            waste: self.waste,
            ml: self.ml,
        }
    }

    fn encode(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        out.extend(self.waste.to_le_bytes());
        out.extend(self.ml.to_le_bytes());
        out.extend(self.done_ms.to_le_bytes());
        out
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        const BAD: &str = "反应釜存档无效";
        let [VERSION, rest @ ..] = bytes else {
            return Err(BAD.into());
        };
        if rest.len() != 16 {
            return Err(BAD.into());
        }
        let word = |i: usize| u32::from_le_bytes(rest[i..i + 4].try_into().unwrap());
        let out = Self {
            waste: word(0),
            ml: word(4),
            done_ms: u64::from_le_bytes(rest[8..].try_into().unwrap()),
        };
        if out.waste > WASTE_CAP || out.ml > TANK_ML || out.done_ms >= UNIT_MS {
            return Err(BAD.into());
        }
        Ok(out)
    }
}
