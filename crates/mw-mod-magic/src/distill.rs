//! 药草蒸馏器站点：2 束药草加 100 毫升水蒸成 1 份药草精，8 秒、每秒 8 能，随方块独立存档。
//!
//! 规则取自 `mw-rites::magic_ritual_circles_later` 的 `Distillery`（断电不前进，耗能不取整）。
//! 电网在站点之外：宿主按电网状态用 `power` 喂入，站点只报“要多少电”（视图的 `demand_per_s`）与累计耗能。
//! 规则对象没有只读访问器，站点自己记剩余毫秒，读档时用规则对象重放。
//!
//! 站点命令（宿主发 `<操作> x y z <参数>`）：
//! `herbs 束数`、`water 毫升`（装料，超容量只收装得下的，输出实收量，4 字节小端）、
//! `power 0|1`、`start`（原料够才扣并开始）、`collect`（取走药草精，输出份数，4 字节小端）。
//! `store herb_bundle 件数`（玩家交来药草束，全部装得下才收）、
//! `unload herb_extract 份数`（宿主把药草精搬进出货盘）。
//! 拆除回执 `stock:herbs=…,water=…,extract=…`。

use crate::tuning::{DISTILL_HERB_CAP, DISTILL_WATER_CAP_ML};
use mw_rites::magic_ritual_circles_later::{
    Distillery, DISTILL_HERBS, DISTILL_MS, DISTILL_POWER, DISTILL_WATER_ML,
};
use mw_runtime::sites::world_link::Stocked;
use mw_runtime::sites::{parse, Site};
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const DISTILL_ID: &str = "base:herb_distillery_site";

/// 蒸馏器的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DistillView {
    /// 药草束数。
    pub herbs: u32,
    /// 水箱毫升。
    pub water_ml: u32,
    /// 已蒸好待取的药草精。
    pub extract: u32,
    /// 本批剩余毫秒，空闲为 `None`。
    pub left_ms: Option<u64>,
    /// 当前是否通电（宿主喂入）。
    pub powered: bool,
    /// 正在蒸馏时每秒要的能量，空闲为 0。
    pub demand_per_s: u64,
    /// 累计耗能，毫单位。
    pub used_milli: u64,
}

const HERB: &str = "herb_bundle";
const EXTRACT: &str = "herb_extract";

impl Stocked for DistillView {
    fn stock(&self) -> Vec<(String, u64)> {
        vec![(EXTRACT.to_owned(), u64::from(self.extract))]
    }

    fn accepts(&self, item: &str) -> u64 {
        if item == HERB {
            u64::from(DISTILL_HERB_CAP - self.herbs)
        } else {
            0
        }
    }
}

/// 一台药草蒸馏器。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HerbDistillery {
    rule: Distillery,
    herbs: u32,
    water_ml: u32,
    extract: u32,
    left_ms: Option<u64>,
    powered: bool,
    used_milli: u64,
}

impl HerbDistillery {
    fn new() -> Self {
        Self {
            rule: Distillery::default(),
            herbs: 0,
            water_ml: 0,
            extract: 0,
            left_ms: None,
            powered: false,
            used_milli: 0,
        }
    }
}

fn load(have: &mut u32, cap: u32, n: u32) -> u32 {
    let take = n.min(cap - *have);
    *have += take;
    take
}

impl Site for HerbDistillery {
    const ID: &'static str = DISTILL_ID;
    type View = DistillView;

    fn place(args: &[&str]) -> Result<Self, String> {
        if !args.is_empty() {
            return Err("放置不带参数".into());
        }
        Ok(Self::new())
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("herbs", [n]) => {
                let got = load(&mut self.herbs, DISTILL_HERB_CAP, parse(n)?);
                Ok(got.to_le_bytes().to_vec())
            }
            ("store", [HERB, n]) => {
                let n: u32 = parse(n)?;
                if n > DISTILL_HERB_CAP - self.herbs {
                    return Err("装不下".into());
                }
                self.herbs += n;
                Ok(Vec::new())
            }
            ("unload", [EXTRACT, n]) => {
                let n: u32 = parse(n)?;
                self.extract = self.extract.checked_sub(n).ok_or("没有这么多药草精")?;
                Ok(Vec::new())
            }
            ("water", [n]) => {
                let got = load(&mut self.water_ml, DISTILL_WATER_CAP_ML, parse(n)?);
                Ok(got.to_le_bytes().to_vec())
            }
            ("power", [p]) => {
                self.powered = match *p {
                    "0" => false,
                    "1" => true,
                    _ => return Err("供电应为 0 或 1".into()),
                };
                Ok(Vec::new())
            }
            ("start", []) => {
                let (mut h, mut w) = (self.herbs, self.water_ml);
                self.rule.start(&mut h, &mut w).map_err(|e| e.to_string())?;
                (self.herbs, self.water_ml) = (h, w);
                self.left_ms = Some(DISTILL_MS);
                Ok(Vec::new())
            }
            ("collect", []) => {
                let n = std::mem::take(&mut self.extract);
                Ok(n.to_le_bytes().to_vec())
            }
            _ => Err("不认识的操作或参数".into()),
        }
    }

    fn dismantle(&mut self, _: Option<u64>) -> Result<Vec<u8>, String> {
        // 在制的一批已扣的料不退：规则只在开批时扣一次，这里与规则一致。
        Ok(format!(
            "stock:herbs={},water={},extract={}",
            self.herbs, self.water_ml, self.extract
        )
        .into_bytes())
    }

    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        self.left_ms
            .filter(|_| self.powered)
            .and_then(NonZeroU64::new)
    }

    fn advance(&mut self, from: u64, to: u64, _: u64) -> bool {
        let Some(left) = self.left_ms.filter(|_| self.powered) else {
            return false;
        };
        let dt = to - from;
        let (done, milli) = self.rule.step(dt, true);
        self.used_milli += milli;
        self.extract += done;
        self.left_ms = (done == 0).then(|| left - dt.min(left));
        true
    }

    fn view(&self) -> DistillView {
        DistillView {
            herbs: self.herbs,
            water_ml: self.water_ml,
            extract: self.extract,
            left_ms: self.left_ms,
            powered: self.powered,
            demand_per_s: if self.left_ms.is_some() {
                DISTILL_POWER
            } else {
                0
            },
            used_milli: self.used_milli,
        }
    }

    fn encode(&self) -> Vec<u8> {
        let mut out = vec![1];
        for n in [self.herbs, self.water_ml, self.extract] {
            out.extend(n.to_le_bytes());
        }
        out.push(u8::from(self.powered));
        out.extend(self.left_ms.map_or(u64::MAX, |l| l).to_le_bytes());
        out.extend(self.used_milli.to_le_bytes());
        out
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let [1, rest @ ..] = bytes else {
            return Err("存档版本不符".into());
        };
        if rest.len() != 12 + 1 + 8 + 8 {
            return Err("存档长度不符".into());
        }
        let u32_at = |i: usize| u32::from_le_bytes(rest[i..i + 4].try_into().unwrap());
        let u64_at = |i: usize| u64::from_le_bytes(rest[i..i + 8].try_into().unwrap());
        let mut d = Self::new();
        (d.herbs, d.water_ml, d.extract) = (u32_at(0), u32_at(4), u32_at(8));
        d.powered = match rest[12] {
            0 => false,
            1 => true,
            _ => return Err("供电标记无效".into()),
        };
        let left = u64_at(13);
        d.used_milli = u64_at(21);
        if d.herbs > DISTILL_HERB_CAP || d.water_ml > DISTILL_WATER_CAP_ML {
            return Err("存量超出容量".into());
        }
        if left != u64::MAX {
            if left == 0 || left > DISTILL_MS {
                return Err("剩余时间无效".into());
            }
            // 用规则对象重放：开一批再走过已蒸的部分。
            let (mut h, mut w) = (DISTILL_HERBS, DISTILL_WATER_ML);
            d.rule.start(&mut h, &mut w).map_err(|e| e.to_string())?;
            d.rule.step(DISTILL_MS - left, true);
            d.left_ms = Some(left);
        }
        Ok(d)
    }
}
