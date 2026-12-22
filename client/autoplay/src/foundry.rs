//! 熔铸线：化料的机器、流体管、铸造机排成一行，旁边一行电缆接二级发电机。
//! 炼铝的电解机要三档电，电缆行里夹一台三档变压器。

use crate::bot::{Bot, Stuck};
use crate::diary::Doing;
use crate::know::{How, Way};
use mw_world::BlockPos;
use std::collections::BTreeMap;

/// 自动玩家会搭的化料机器。
const MELTERS: [&str; 2] = ["melter_t2", "electrolyzer_t3"];
/// 浇铸用的机器。
const CASTER: &str = "caster_t2";
/// 找地方时离脚下最远几格。
const REACH: i32 = 7;

/// 电缆行从化料机那头数起，依次摆什么。
fn wires(from: &str) -> [&'static str; 4] {
    if from == "electrolyzer_t3" {
        ["cable_t3", "transformer_t3", "cable_t2", "generator_t2"]
    } else {
        ["cable_t2", "cable_t2", "cable_t2", "generator_t2"]
    }
}

/// 每件东西相对化料机摆在哪。管里默认从坐标小的一端流到大的一端，所以化料机在西头。
fn plan<'a>(from: &'a str, to: &'a str) -> Vec<(&'a str, [i32; 3])> {
    let mut plan = vec![
        (from, [0, 0, 0]),
        ("fluid_pipe", [1, 0, 0]),
        (to, [2, 0, 0]),
    ];
    plan.extend((0..).zip(wires(from)).map(|(x, k)| (k, [x, 0, 1])));
    plan
}

/// 搭一条线要的全部东西和件数。
pub(crate) fn parts(from: &str, to: &str) -> Vec<(String, u32)> {
    let mut out: BTreeMap<&str, u32> = BTreeMap::new();
    for k in [from, "fluid_pipe", to].into_iter().chain(wires(from)) {
        *out.entry(k).or_default() += 1;
    }
    out.into_iter().map(|(k, n)| (k.to_owned(), n)).collect()
}

/// 把“化料”和“浇铸”两条流体配方接成一条做法。读不到流体配方就一条也没有。
pub(crate) fn ways(ways: &mut BTreeMap<String, Vec<Way>>) {
    let Ok(book) = mw_play::station_book() else {
        return;
    };
    let fluids = book.fluids();
    let melts = fluids
        .iter()
        .filter(|m| MELTERS.contains(&m.station.as_str()) && m.fluids_in.is_empty());
    for m in melts {
        let ([(ore, per)], [(fluid, ml)]) = (&m.items_in[..], &m.fluids_out[..]) else {
            continue;
        };
        for c in fluids.iter().filter(|c| c.station == CASTER) {
            let ([(want, need)], Some((item, out))) = (&c.fluids_in[..], c.items_out.first())
            else {
                continue;
            };
            // 化一份铸回原样没有意义；化不尽的零头会留在罐里挡住下一种料，也不要。
            if want != fluid || item == ore || need % ml != 0 {
                continue;
            }
            let times = need / ml;
            let mut inputs = vec![(ore.clone(), per * times)];
            inputs.extend(c.items_in.iter().cloned());
            ways.entry(item.clone()).or_default().push(Way {
                how: How::Melt(m.station.clone(), CASTER.to_owned(), item.clone()),
                inputs,
                out: *out,
                secs: f64::from(m.time_ms * times + c.time_ms) / 1000.0,
            });
        }
    }
}

impl Bot {
    /// 用熔铸线做 `lots` 份。
    pub(crate) fn pour(
        &mut self,
        from: &str,
        to: &str,
        w: &Way,
        lots: u32,
        depth: u32,
    ) -> Result<(), Stuck> {
        let at = self.foundry(from, to, depth)?;
        let caster = at.offset([2, 0, 0]);
        self.collect(caster)?;
        self.unload(caster)?;
        self.unload(at)?;
        let (charge, base) = w.inputs.split_first().ok_or("熔铸要有料")?;
        // 少放一件，化出来的零头就留在铸造机罐里，别的料再也进不去。
        for (k, c) in &w.inputs {
            if self.have(k) < c * lots {
                return Err(format!("熔铸时少了 {k}"));
            }
        }
        self.choose(caster, w, base)?;
        for (k, c) in base {
            self.feed(caster, k, c * lots)?;
        }
        self.feed(at, &charge.0, charge.1 * lots)?;
        let was = std::mem::replace(&mut self.diary.doing, Doing::Wait);
        let made = self.await_batch(caster, w, lots, depth);
        self.diary.doing = was;
        let why = self.game.machine_status(at, &self.items);
        self.collect(caster)?;
        self.unload(caster)?;
        self.unload(at)?;
        if made.is_err() {
            // 罐里剩着别的料会一直堵着，拆下来，下次重摆。
            self.uproot(caster, to)?;
        }
        let left = self.game.industry().and_then(|i| {
            i.read_machine(at, |unit| {
                let tank = unit.tanks_out.first()?.read().ok()?.contents();
                tank.map(|(_, ml)| ml)
            })
        });
        let left = left.flatten().unwrap_or(0);
        made.map_err(|e| {
            let why = why.unwrap_or_default();
            format!("{e}；化料那台：{why}，罐里还剩 {left} 毫升")
        })
    }

    /// 一条搭好、有燃料的熔铸线，返回化料机的位置。
    fn foundry(&mut self, from: &str, to: &str, depth: u32) -> Result<BlockPos, Stuck> {
        let known = self
            .foundries
            .iter()
            .find(|f| f.0 == from && f.1 == to)
            .map(|f| f.2);
        let at = match known {
            Some(at) => {
                self.patch(at, from, to, depth)?;
                at
            }
            None => {
                let parts = parts(from, to);
                self.supply(&parts, 1, depth)?;
                let at = self.lay_out(from, to);
                for (k, n) in &parts {
                    self.release(k, *n);
                }
                let at = at?;
                self.foundries.push((from.to_owned(), to.to_owned(), at));
                at
            }
        };
        let engine = at.offset([3, 0, 1]);
        self.face(engine)?;
        self.refuel(engine, depth)?;
        Ok(at)
    }

    /// 旧线上少了哪件就补哪件。
    fn patch(&mut self, at: BlockPos, from: &str, to: &str, depth: u32) -> Result<(), Stuck> {
        self.face(at)?;
        for (item, d) in plan(from, to) {
            let p = at.offset(d);
            if !self.is_solid(p) {
                self.obtain(item, 1, depth + 1)?;
                self.place_firmly(item, p)?;
            }
        }
        Ok(())
    }

    /// 照 `plan` 一件件摆下；有一件摆不成就把前面的拆回来。
    fn put_down(&mut self, at: BlockPos, plan: &[(&str, [i32; 3])]) -> Result<(), Stuck> {
        for (i, (item, d)) in plan.iter().enumerate() {
            let p = at.offset(*d);
            if let Err(e) = self.place_firmly(item, p) {
                for (item, d) in &plan[..i] {
                    self.uproot(at.offset(*d), item)?;
                }
                return Err(format!("搭熔铸线摆 {item}：{e}"));
            }
        }
        Ok(())
    }

    /// 挑一块四乘二的平地摆下整条线；没有现成的就平整一块。
    fn lay_out(&mut self, from: &str, to: &str) -> Result<BlockPos, Stuck> {
        let plan = plan(from, to);
        let me = self.cell();
        let mut why = "附近没有四乘二的平地搭熔铸线".to_owned();
        let mut tries = 0;
        let near = (-REACH..=REACH).flat_map(|x| (-REACH..=REACH).map(move |z| (x, z)));
        let mut near: Vec<_> = near.collect();
        near.sort_unstable_by_key(|(x, z)| (x * x + z * z, *x, *z));
        for dig in [false, true] {
            for (x, z) in &near {
                for y in [0, 1, -1] {
                    let at = me.offset([*x, y, *z]);
                    let cells: Vec<BlockPos> = (0..4)
                        .flat_map(|x| [at.offset([x, 0, 0]), at.offset([x, 0, 1])])
                        .collect();
                    let bad = cells.iter().any(|p| {
                        !self.is_solid(p.offset([0, -1, 0]))
                            || self.wet(*p)
                            || crate::power::FLAT.iter().any(|d| self.wet(p.offset(*d)))
                            || *p == me
                            || self.shades(*p)
                            || self.mine.contains(&[p.x, p.y, p.z])
                            || (!dig && !self.stands(*p))
                    });
                    if bad || self.level(&cells).is_err() {
                        continue;
                    }
                    match self.put_down(at, &plan) {
                        Ok(()) => return Ok(at),
                        Err(e) => why = e,
                    }
                    tries += 1;
                    if tries > 3 {
                        return Err(why);
                    }
                }
            }
        }
        Err(why)
    }
}
