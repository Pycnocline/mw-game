//! 析谐炉站点：放进去的物品逐件析成谐质，存在炉内各自的输出罐里，随方块独立存档。
//!
//! 耗时、耗能与罐容取自 `mw-magic::furnace`；能析什么、析出多少看基础材料谐谱表。
//! 开工前核对这件物品的每种谐质都放得下，放不下就不扣料。电网在站点之外：宿主按视图的
//! 需求申请功率，用 `power` 喂回；开新一批前站点记成没电，喂过才前进。
//!
//! 站点命令（宿主发 `<操作> x y z <参数>`）：
//! - `store 物品 件数`：放入原料；炉里一次只放一种，装不下整笔不收；
//! - `drain 谐质 数量`：从输出罐取出至多这么多，输出 `谐质=数量`；
//! - `power 0|1`。
//!
//! 拆除回执 `stock:input=物品*件数;tanks:谐质=数量,…`。

use crate::base_spectra::base_spectrum;
use crate::table_codec::essence_list;
use crate::tuning::FURNACE_INPUT_CAP;
use mw_magic::{dissolve_ms, Essence, Spectrum, FURNACE_POWER, TANK_CAP};
use mw_runtime::sites::power_link::Powered;
use mw_runtime::sites::supply_link::Supplies;
use mw_runtime::sites::world_link::Stocked;
use mw_runtime::sites::{parse, Site};
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const FURNACE_ID: &str = "base:essence_furnace_site";

/// 析谐炉的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FurnaceView {
    /// 排队的原料与件数。
    pub input: Option<(String, u32)>,
    /// 各输出罐的存量。
    pub tanks: Spectrum,
    /// 在析的一件剩余毫秒，空闲为 `None`。
    pub left_ms: Option<u64>,
    /// 当前是否通电。
    pub powered: bool,
    /// 排队的下一件因哪种罐装不下而等待，还差多少。
    pub waiting: Option<(Essence, u32)>,
}

impl Powered for FurnaceView {
    fn demand_per_s(&self) -> u64 {
        if self.left_ms.is_some() {
            FURNACE_POWER
        } else {
            0
        }
    }

    fn powered(&self) -> bool {
        self.powered
    }
}

impl Supplies for FurnaceView {
    fn supply(&self, kind: &str) -> u32 {
        Essence::from_key(kind).map_or(0, |e| self.tanks[e])
    }
}

impl Stocked for FurnaceView {
    /// 产物是谐质，不进出货盘。
    fn stock(&self) -> Vec<(String, u64)> {
        Vec::new()
    }

    fn accepts(&self, item: &str) -> u64 {
        if base_spectrum(item).is_none() {
            return 0;
        }
        match &self.input {
            Some((held, n)) if held == item => u64::from(FURNACE_INPUT_CAP - n),
            Some(_) => 0,
            None => u64::from(FURNACE_INPUT_CAP),
        }
    }
}

/// 一座析谐炉。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EssenceFurnace {
    input: Option<(String, u32)>,
    tanks: Spectrum,
    job: Option<(Spectrum, u64)>,
    powered: bool,
}

impl EssenceFurnace {
    /// 排队的下一件缺哪种空间。
    fn lack(&self) -> Option<(Essence, u32)> {
        let spec = base_spectrum(&self.input.as_ref()?.0)?;
        let short = |(e, n): (Essence, u32)| {
            let free = TANK_CAP.saturating_sub(self.tanks[e]);
            (n > free).then(|| (e, n - free))
        };
        let lack = spec.iter().find_map(short);
        lack
    }

    /// 空闲且放得下时扣一件开工。
    fn try_start(&mut self) {
        if self.job.is_some() || self.lack().is_some() {
            return;
        }
        let Some((item, n)) = self.input.as_mut() else {
            return;
        };
        let Some(spec) = base_spectrum(item) else {
            return;
        };
        *n -= 1;
        if *n == 0 {
            self.input = None;
        }
        self.job = Some((spec, dissolve_ms(&spec)));
    }
}

impl Site for EssenceFurnace {
    const ID: &'static str = FURNACE_ID;
    type View = FurnaceView;

    fn place(args: &[&str]) -> Result<Self, String> {
        if !args.is_empty() {
            return Err("放置不带参数".into());
        }
        Ok(Self::default())
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        let out = match (op, args) {
            ("store", [item, n]) => {
                let n: u32 = parse(n)?;
                if n == 0 || u64::from(n) > self.view().accepts(item) {
                    return Err("装不下或析不出谐质".into());
                }
                let held = self.input.get_or_insert_with(|| ((*item).to_owned(), 0));
                held.1 += n;
                Vec::new()
            }
            ("drain", [e, n]) => {
                let e = Essence::from_key(e).ok_or("未知谐质")?;
                let got = self.tanks[e].min(parse(n)?);
                self.tanks[e] -= got;
                format!("{}={got}", e.key()).into_bytes()
            }
            ("power", [p]) => {
                self.powered = match *p {
                    "0" => false,
                    "1" => true,
                    _ => return Err("供电应为 0 或 1".into()),
                };
                return Ok(Vec::new());
            }
            _ => return Err("不认识的操作或参数".into()),
        };
        if self.job.is_none() {
            self.powered = false;
            self.try_start();
        }
        Ok(out)
    }

    fn dismantle(&mut self, _: Option<u64>) -> Result<Vec<u8>, String> {
        let input = self
            .input
            .as_ref()
            .map_or_else(String::new, |(i, n)| format!("{i}*{n}"));
        Ok(format!("stock:input={input};tanks:{}", essence_list(&self.tanks)).into_bytes())
    }

    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        self.job
            .filter(|_| self.powered)
            .and_then(|(_, left)| NonZeroU64::new(left))
    }

    fn advance(&mut self, from: u64, to: u64, _: u64) -> bool {
        let mut dt = to - from;
        let mut changed = false;
        while self.powered && dt > 0 {
            let Some((spec, left)) = self.job else { break };
            let ran = dt.min(left);
            dt -= ran;
            changed = true;
            if ran < left {
                self.job = Some((spec, left - ran));
                break;
            }
            self.job = None;
            self.tanks.add(&spec, 1);
            self.try_start();
            self.powered = self.job.is_some();
        }
        changed
    }

    fn view(&self) -> FurnaceView {
        FurnaceView {
            input: self.input.clone(),
            tanks: self.tanks,
            left_ms: self.job.map(|(_, left)| left),
            powered: self.powered,
            waiting: self.job.is_none().then(|| self.lack()).flatten(),
        }
    }

    fn encode(&self) -> Vec<u8> {
        let mut out = vec![1, u8::from(self.powered)];
        let (item, n) = self.input.clone().unwrap_or_default();
        out.push(item.len() as u8);
        out.extend(item.as_bytes());
        out.extend(n.to_le_bytes());
        self.tanks
            .0
            .iter()
            .for_each(|v| out.extend(v.to_le_bytes()));
        if let Some((spec, left)) = self.job {
            spec.0.iter().for_each(|v| out.extend(v.to_le_bytes()));
            out.extend(left.to_le_bytes());
        }
        out
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        const BAD: &str = "析谐炉存档无效";
        let [1, powered @ (0 | 1), len, rest @ ..] = bytes else {
            return Err(BAD.into());
        };
        let len = usize::from(*len);
        if rest.len() < len + 4 + 40 {
            return Err(BAD.into());
        }
        let (item, rest) = rest.split_at(len);
        let word = |b: &[u8], i: usize| u32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap());
        let spectrum = |b: &[u8]| Spectrum(std::array::from_fn(|i| word(b, i)));
        let n = word(rest, 0);
        let tanks = spectrum(&rest[4..]);
        let job = match &rest[44..] {
            [] => None,
            j if j.len() == 48 => {
                Some((spectrum(j), u64::from_le_bytes(j[40..].try_into().unwrap())))
            }
            _ => return Err(BAD.into()),
        };
        let item = std::str::from_utf8(item).map_err(|_| BAD)?;
        let input = (!item.is_empty()).then(|| (item.to_owned(), n));
        let item_ok = input.as_ref().map_or(n == 0, |(i, n)| {
            base_spectrum(i).is_some() && (1..=FURNACE_INPUT_CAP).contains(n)
        });
        let over = tanks.0.iter().any(|&v| v > TANK_CAP);
        if !item_ok || over || job.is_some_and(|(s, l)| l == 0 || l > dissolve_ms(&s)) {
            return Err(BAD.into());
        }
        Ok(Self {
            input,
            tanks,
            job,
            powered: *powered == 1,
        })
    }
}
