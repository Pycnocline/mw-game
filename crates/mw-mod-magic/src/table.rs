//! 注谐台站点：一座台自带一个谐罐，按档位速率从罐里给一次注谐供料，随方块独立存档。
//!
//! 规则取自 `mw-magic::magic_infusion_interface`（速率 1 级 5 谐每秒、2 级 10 谐每秒）。
//! 三级台接存储网络与机械臂，属于网络线，不在这里。
//! 站点命令（宿主发 `<操作> x y z <参数>`）：
//! - `place 档位`：1 或 2；
//! - `fill 谐质 数量`：往罐里灌，输出实际灌入量（4 字节小端），别种谐质或满罐不收；
//! - `drain 数量`：从罐里取出，输出 `谐质=数量`（一罐只装一种，要换种先取空）；
//! - `start 谐质 数量 …`：开始一次注谐，需求由宿主按配方给出；
//! - `collect`：注谐到齐后收走，未到齐时报错。
//!
//! 拆除回执 `tank:谐质=数量;infusion:谐质=数量,…`：罐里剩的与已投入注谐的，宿主据此退还。

use crate::table_codec::{decode_table, encode_table, essence_list};
use crate::tuning::{TABLE_TANK_T1, TABLE_TANK_T2};
use mw_magic::magic_infusion_interface::{Feeder, Tank};
use mw_magic::{Essence, Infusion, Spectrum};
use mw_runtime::sites::{next_second, parse, Site};
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const TABLE_ID: &str = "base:infusion_table";

/// 注谐台的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableView {
    /// 档位。
    pub tier: u8,
    /// 罐里的谐质与数量，空罐为 `None`。
    pub tank: Option<(Essence, u32)>,
    /// 罐容量。
    pub tank_cap: u32,
    /// 正在进行的注谐还缺什么，没有注谐为 `None`。
    pub missing: Option<Spectrum>,
    /// 注谐是否已到齐、等待收取。
    pub done: bool,
}

/// 注谐进行中的状态：完整需求、进度与供料器。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Run {
    pub need: Spectrum,
    pub inf: Infusion,
}

/// 一座注谐台。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InfusionTable {
    pub(crate) tier: u8,
    pub(crate) tank: Tank,
    pub(crate) feeder: Feeder,
    pub(crate) run: Option<Run>,
}

pub(crate) fn tank_for(tier: u8) -> Tank {
    if tier == 1 {
        debug_assert_eq!(TABLE_TANK_T1, Tank::normal().cap());
        Tank::normal()
    } else {
        debug_assert_eq!(TABLE_TANK_T2, Tank::reinforced().cap());
        Tank::reinforced()
    }
}

impl InfusionTable {
    fn build(tier: u8) -> Result<Self, String> {
        let feeder = Feeder::for_tier(tier).ok_or("注谐台档位应为 1 或 2")?;
        Ok(Self {
            tier,
            tank: tank_for(tier),
            feeder,
            run: None,
        })
    }

    fn working(&self) -> bool {
        self.run.as_ref().is_some_and(|r| !r.inf.done())
    }
}

impl Site for InfusionTable {
    const ID: &'static str = TABLE_ID;
    type View = TableView;

    fn place(args: &[&str]) -> Result<Self, String> {
        match args {
            [t] => Self::build(parse(t)?),
            _ => Err("放置参数应为 档位".into()),
        }
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("fill", [e, n]) => {
                let e = Essence::from_key(e).ok_or("未知谐质")?;
                let n: u32 = parse(n)?;
                let left = self.tank.fill(e, n);
                Ok((n - left).to_le_bytes().to_vec())
            }
            ("drain", [n]) => {
                // 取出至多 n 谐，输出“谐质=数量”；空罐输出空文本。
                let kind = self.tank.content().map(|(e, _)| e);
                let got = self.tank.drain(parse(n)?);
                Ok(kind
                    .map_or(String::new(), |e| format!("{}={got}", e.key()))
                    .into_bytes())
            }
            ("start", words) if !words.is_empty() && words.len() % 2 == 0 => {
                if self.run.is_some() {
                    return Err("注谐台忙".into());
                }
                let mut need = Spectrum::default();
                for p in words.chunks_exact(2) {
                    let e = Essence::from_key(p[0]).ok_or("未知谐质")?;
                    let n: u32 = parse(p[1])?;
                    if n == 0 || need[e] > 0 {
                        return Err("数量为零或谐质重复".into());
                    }
                    need[e] = n;
                }
                self.run = Some(Run {
                    need,
                    inf: Infusion::new(need),
                });
                Ok(Vec::new())
            }
            ("collect", []) => match &self.run {
                Some(r) if r.inf.done() => {
                    self.run = None;
                    Ok(Vec::new())
                }
                Some(_) => Err("注谐尚未到齐".into()),
                None => Err("没有进行中的注谐".into()),
            },
            _ => Err("不认识的操作或参数".into()),
        }
    }

    fn dismantle(&mut self, _: Option<u64>) -> Result<Vec<u8>, String> {
        let tank = self
            .tank
            .content()
            .map(|(e, n)| format!("{}={n}", e.key()))
            .unwrap_or_default();
        let taken = self.run.as_ref().map_or(Spectrum::default(), |r| {
            let mut t = r.need;
            for (a, b) in t.0.iter_mut().zip(r.inf.missing().0) {
                *a -= b;
            }
            t
        });
        Ok(format!("tank:{tank};infusion:{}", essence_list(&taken)).into_bytes())
    }

    fn delay_ms(&self, now: u64) -> Option<NonZeroU64> {
        (self.working() && self.tank.content().is_some())
            .then(|| next_second(now))
            .flatten()
    }

    fn advance(&mut self, from: u64, to: u64, _: u64) -> bool {
        let Some(run) = self.run.as_mut().filter(|r| !r.inf.done()) else {
            return false;
        };
        let before = (self.tank.content(), run.inf.missing());
        self.feeder.step(to - from, &mut run.inf, &mut self.tank);
        before != (self.tank.content(), run.inf.missing())
    }

    fn view(&self) -> TableView {
        TableView {
            tier: self.tier,
            tank: self.tank.content(),
            tank_cap: self.tank.cap(),
            missing: self.run.as_ref().map(|r| r.inf.missing()),
            done: self.run.as_ref().is_some_and(|r| r.inf.done()),
        }
    }

    fn encode(&self) -> Vec<u8> {
        encode_table(self)
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        decode_table(bytes)
    }
}
