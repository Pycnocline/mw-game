//! 木蜂箱的手工蜂框：调湿、调温、增变、稳定、增产、延寿。
//! 每个蜂框自装入起每周期磨损 1 点，60 周期后失效；结算在失效时刻分段，结果与更新频率无关。
//! 命令：`frame add 名 [方向]`（方向 1 或 -1，仅调湿、调温用）、`frame remove 名`。
//! 延寿只在换入蜂王时生效。数值取自 `mw-crops` 的提议值。
use crate::io::Ports;
use crate::HusbandrySystem;
use mw_crops::bio_cls_module_later::{self as rules, Frame};
use mw_genome::bio_breeding_genome::APIARY_WOOD_CYCLE_MS;
use mw_genome::{Accum, Dec, Enc, Space};
use mw_husbandry::{BeeRules, HiveEvent, HiveReport};
use std::cell::Cell;
use std::collections::BTreeMap;

const ALL: [Frame; 6] = [
    Frame::Humid,
    Frame::Mutate,
    Frame::Stable,
    Frame::Yield,
    Frame::Life,
    Frame::Climate,
];

/// 一枚已装蜂框。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fitted {
    /// 种类。
    pub frame: Frame,
    /// 装入时刻，毫秒。
    pub at_ms: u64,
    /// 调湿、调温的方向。
    pub dir: i8,
}
impl Fitted {
    fn expiry(&self) -> u64 {
        self.at_ms + u64::from(rules::FRAME_DURABILITY) * APIARY_WOOD_CYCLE_MS
    }
}

/// 木蜂箱的蜂框与增产余量。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Frames {
    pub(crate) fitted: Vec<Fitted>,
    yield_acc: BTreeMap<String, u32>,
}

impl Frames {
    fn active(&self, t: u64) -> Vec<Fitted> {
        self.fitted
            .iter()
            .copied()
            .filter(|f| f.expiry() > t)
            .collect()
    }
    pub(crate) fn ids(&self, t: u64) -> Vec<String> {
        self.active(t).iter().map(|f| f.frame.id().into()).collect()
    }
    /// 下一个蜂框失效时刻。
    pub(crate) fn next_expiry(&self, after: u64) -> Option<u64> {
        self.fitted
            .iter()
            .map(Fitted::expiry)
            .filter(|&t| t > after)
            .min()
    }
    pub(crate) fn encode(&self, e: &mut Enc) {
        e.u8(self.fitted.len() as u8);
        for f in &self.fitted {
            e.u8(ALL.iter().position(|x| *x == f.frame).unwrap_or(0) as u8)
                .u64(f.at_ms)
                .u8(f.dir as u8);
        }
        e.u32(self.yield_acc.len() as u32);
        for (k, v) in &self.yield_acc {
            e.str(k).u32(*v);
        }
    }
    pub(crate) fn decode(d: &mut Dec<'_>) -> Result<Self, String> {
        let mut s = Self::default();
        for _ in 0..d.u8()? {
            let frame = *ALL.get(usize::from(d.u8()?)).ok_or("未知蜂框")?;
            if s.fitted.iter().any(|f| f.frame == frame) {
                return Err("蜂框重复".into());
            }
            s.fitted.push(Fitted {
                frame,
                at_ms: d.u64()?,
                dir: (d.u8()? as i8).clamp(-1, 1),
            });
        }
        for _ in 0..d.u32()? {
            let k = d.str()?.to_owned();
            s.yield_acc.insert(k, d.u32()?);
        }
        Ok(s)
    }
}

fn rules_with(base: &BeeRules, on: &[Frame]) -> BeeRules {
    let mut r = base.clone();
    for row in &mut r.mutations.rules {
        row.chance = rules::frame_mutation_bp(u32::from(row.chance), on) as u16;
    }
    r
}

impl HusbandrySystem {
    /// 木蜂箱推进到 `now`；`io` 是共用端口，蜂框改的气候只对蜂箱生效。额外产出（增产蜂框）并入返回的物品。
    pub(crate) fn advance_house(
        &mut self,
        now: u64,
        io: &Ports,
    ) -> (HiveReport, Vec<(String, u32)>) {
        let mut cuts: Vec<u64> = self
            .frames
            .fitted
            .iter()
            .map(Fitted::expiry)
            .filter(|&t| t > self.now && t < now)
            .collect();
        cuts.sort_unstable();
        cuts.push(now);
        let (mut report, mut extra, mut from) = (HiveReport::default(), vec![], self.now);
        for to in cuts {
            let on = self.frames.active(from);
            let kinds: Vec<Frame> = on.iter().map(|f| f.frame).collect();
            let mut site = io.site.clone();
            for f in &on {
                site.climate = rules::frame_shift(f.frame, site.climate, f.dir);
            }
            let seg = Ports {
                site,
                free: Cell::new(io.free.get()),
                medium: io.medium,
                power: io.power,
            };
            let r = rules_with(&self.rules.bees, &kinds);
            let products = self
                .house
                .queen()
                .map(|q| {
                    self.rules.bees.species[self.rules.bees.stats(&q.genome).species]
                        .products
                        .clone()
                })
                .unwrap_or_default();
            let part = self.house.advance_to(to, &r, &seg);
            io.free.set(seg.free.get());
            let percent = rules::frame_yield_percent(&kinds) - 100;
            let cycles = part
                .events
                .iter()
                .filter(|e| matches!(e, HiveEvent::CycleDone { .. }))
                .count();
            for p in products
                .iter()
                .filter(|p| p.cap_items.is_none() && percent > 0)
            {
                let mut acc = Accum {
                    rem: self.frames.yield_acc.get(&p.item).copied().unwrap_or(0),
                };
                let n = acc.add(p.rate_milli, percent, cycles as u32);
                self.frames.yield_acc.insert(p.item.clone(), acc.rem);
                if n > 0 && io.short_by(&[(p.item.as_str(), n)]).is_empty() {
                    extra.push((p.item.clone(), n));
                }
            }
            report.events.extend(part.events);
            report.power_ms += part.power_ms;
            from = to;
        }
        (report, extra)
    }

    /// 蜂王换入后按延寿、增变蜂框改寿命。
    pub(crate) fn fit_life(&mut self, now: u64) {
        let kinds: Vec<Frame> = self.frames.active(now).iter().map(|f| f.frame).collect();
        let base = self.house.life_left();
        let want = rules::frame_lifespan(base, &kinds);
        self.house
            .adjust_life(i64::from(want).wrapping_sub(i64::from(base)) as i32);
    }

    /// 处理 `frame ...` 命令。
    pub(crate) fn apply_frame(&mut self, args: &[&str]) -> Result<bool, String> {
        let ["frame", op, name, rest @ ..] = args else {
            return Ok(false);
        };
        let frame = ALL
            .into_iter()
            .find(|f| f.id().strip_prefix("base:hive_frame_") == Some(*name))
            .ok_or("未知蜂框")?;
        match *op {
            "add" => {
                if self
                    .frames
                    .fitted
                    .iter()
                    .any(|f| f.frame == frame && f.expiry() > self.now)
                {
                    return Err("该蜂框已装".into());
                }
                let dir = match rest {
                    [] => 1,
                    [d] => d.parse::<i8>().map_err(|_| "无效方向")?.clamp(-1, 1),
                    _ => return Err("蜂框命令参数过多".into()),
                };
                self.frames.fitted.retain(|f| f.frame != frame);
                self.frames.fitted.push(Fitted {
                    frame,
                    at_ms: self.now,
                    dir,
                });
            }
            "remove" => {
                let n = self.frames.fitted.len();
                self.frames.fitted.retain(|f| f.frame != frame);
                if n == self.frames.fitted.len() {
                    return Err("未装该蜂框".into());
                }
            }
            _ => return Err("未知蜂框命令".into()),
        }
        Ok(true)
    }
}
