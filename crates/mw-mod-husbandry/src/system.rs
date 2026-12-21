//! 生物侧单一生产账本，按到期周期结算并分发产物通知。
use crate::io::{num, Ports};
use crate::{Rules, HUSBANDRY_ID};
use mw_genome::{Gene, Genome};
use mw_husbandry::{Hive, HiveEvent, Pen, PenEvent, Pod, Queen, Trough};
use mw_runtime::{Context, System, Wake};
use std::{collections::BTreeMap, sync::Arc};

/// 仅通知已入库的产物。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Produced(pub String, pub u32);
/// 生物设备运行读数。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HusbandrySnapshot {
    /// 未消耗的饲料。
    pub feed: Trough,
    /// 当前家畜的稳定标识。
    pub adult: Option<String>,
    /// 剩余培养基微份。
    pub medium: u32,
    /// 模拟舱累计用能，毫单位。
    pub energy: u64,
    /// 已支付周期的有效进度，毫秒。
    pub progress: u64,
    /// 蜂王剩余周期数。
    pub life: u32,
    /// 可用于下一代的遗传记录，按出生顺序，true 表示母蜂。
    pub offspring: Vec<(bool, Genome)>,
    /// 产物列表。
    pub outputs: BTreeMap<String, u32>,
    /// 已扣除库存与预留的可用空间。
    pub free: u32,
    /// 下一批家畜产物的时刻，缺饲料或空间时为空。
    pub pen_due: Option<u64>,
    /// 模拟舱是否因供电、培养基或空间暂停。
    pub pod_stalled: bool,
}
/// 木蜂箱、饲养栏、模拟舱和统一收集仓。
#[derive(Clone)]
pub struct HusbandrySystem {
    pub(super) rules: Arc<Rules>,
    pub(super) now: u64,
    pub(super) house: Hive,
    pub(super) pod: Pod,
    pub(super) pen: Pen,
    pub(super) adult: Option<usize>,
    pub(super) trough: Trough,
    pub(super) next_pen: Option<u64>,
    pub(super) offspring: Vec<(bool, Genome)>,
    pub(super) power: u32,
    pub(super) medium: u32,
    pub(super) progress: u64,
    pub(super) energy: u64,
    pub(super) capacity: u32,
    pub(super) free: u32,
    pub(super) outputs: BTreeMap<String, u32>,
    pub(super) pod_stalled: bool,
    pub(super) hive_stalled: bool,
    pub(super) pasture: crate::Pasture,
    pub(super) site: crate::Site,
}
impl HusbandrySystem {
    fn wake(&self) -> Wake {
        let hive = (self.house.life_left() != 0 && !self.hive_stalled)
            .then(|| {
                self.now.checked_add(u64::from(
                    self.rules.bees.cycle_ms - self.house.progress_ms(),
                ))
            })
            .flatten();
        let pod = (self.power >= self.rules.pod.power_w && !self.pod_stalled)
            .then(|| {
                self.now
                    .checked_add(self.rules.pod.cycle_ms - self.progress)
            })
            .flatten();
        [hive, pod, self.next_pen]
            .into_iter()
            .flatten()
            .filter(|&t| t > self.now)
            .min()
            .map_or(Wake::Idle, Wake::At)
    }
    fn settle(&mut self, now: u64) -> Vec<Produced> {
        let mut io = Ports {
            site: self.site.clone(),
            free: self.free.into(),
            power: self.power,
            medium: self.medium,
        };
        let mut goods = vec![];
        let bees = self.house.advance_to(now, &self.rules.bees, &io);
        if now > self.now
            && bees.events.is_empty()
            && self.house.progress_ms() == 0
            && self.house.life_left() > 0
        {
            self.hive_stalled = true;
        }
        for event in bees.events {
            match event {
                HiveEvent::CycleDone { produced, .. } => goods.extend(produced),
                HiveEvent::QueenDied { newborn, .. } => {
                    self.site.consume(&newborn.fluid_used);
                    self.offspring.extend(newborn.princess.map(|g| (true, g)));
                    self.offspring
                        .extend(newborn.drones.into_iter().map(|g| (false, g)));
                }
                HiveEvent::Stalled { .. } => self.hive_stalled = true,
            }
        }
        if let Some(i) = self.adult {
            let def = &self.rules.animals[i];
            let before = self.trough.0.get(&def.feed_item).copied();
            for event in self
                .pen
                .advance_to(now, &self.rules.animals, &mut self.trough, 100, &io)
            {
                if let PenEvent::Produced { item, n, .. } = event {
                    goods.push((item, n));
                    self.next_pen = None;
                }
            }
            if self.trough.0.get(&def.feed_item).copied() != before {
                self.next_pen = now.checked_add(def.cycle_ms);
            }
        }
        let pod = self.pod.advance_to(
            now,
            &self.rules.pod,
            std::slice::from_ref(&self.rules.archive),
            &mut io,
        );
        if now != self.now {
            self.pod_stalled = pod.stall.is_some();
        }
        self.progress = (self.progress + pod.power_ms / u64::from(self.rules.pod.power_w))
            % self.rules.pod.cycle_ms;
        self.energy = self.energy.saturating_add(pod.power_ms);
        goods.extend(pod.produced);
        self.now = now;
        self.free = io.free.get();
        self.medium = io.medium;
        goods
            .into_iter()
            .map(|(id, n)| {
                *self.outputs.entry(id.clone()).or_default() += n;
                Produced(id, n)
            })
            .collect()
    }
    fn parent(&self, name: &str) -> Result<Genome, String> {
        let s = self.rules.bees.schema.allele(0, name).ok_or("未知蜂种")?;
        Ok(Genome {
            genes: [s, 1, 1, 1, 1, 1].map(Gene::pure).to_vec(),
            identified: 0,
        })
    }
    fn apply(&mut self, args: &[&str]) -> Result<(), String> {
        match args {
            ["queen", a, b] => {
                self.house.insert_queen(
                    Queen {
                        genome: self.parent(a)?,
                        mate: self.parent(b)?,
                    },
                    &self.rules.bees,
                )?;
                self.hive_stalled = false;
            }
            ["breed"] if self.offspring.len() >= 2 && self.house.life_left() == 0 => {
                self.house.insert_queen(
                    Queen {
                        genome: self
                            .offspring
                            .remove(self.offspring.iter().position(|p| p.0).ok_or("没有母蜂")?)
                            .1,
                        mate: self
                            .offspring
                            .remove(self.offspring.iter().position(|p| !p.0).ok_or("没有雄蜂")?)
                            .1,
                    },
                    &self.rules.bees,
                )?;
                self.free += 2;
                self.hive_stalled = false;
            }
            ["adult", kind] => {
                let name = format!("base:animal_{kind}");
                let i = self
                    .rules
                    .animals
                    .iter()
                    .position(|a| a.id == name)
                    .ok_or("未知动物")?;
                self.pen
                    .add_adult(i as u16, self.now)
                    .map_err(|_| "栏已满")?;
                self.adult = Some(i);
            }
            ["feed", n] => {
                let def = &self.rules.animals[self.adult.ok_or("请先入栏")?];
                let bin = self.trough.0.entry(def.feed_item.clone()).or_default();
                *bin = bin.checked_add(num(n)?).ok_or("饲料过多")?;
            }
            ["pod", power, medium] => {
                self.pod.set_archive(Some(self.rules.archive.id.clone()));
                self.power = num(power)?;
                self.medium = self.medium.checked_add(num(medium)?).ok_or("培养基过多")?;
                self.pod_stalled = self.power < self.rules.pod.power_w;
            }
            ["take", id, n] => {
                let bin = self.outputs.get_mut(*id).ok_or("没有该产物")?;
                let n = num(n)?;
                if n == 0 || n > *bin {
                    return Err("取货数量错误".into());
                }
                *bin -= n;
                self.free += n;
                if *bin == 0 {
                    self.outputs.remove(*id);
                }
                self.hive_stalled = false;
                self.pod_stalled = false;
            }
            ["capacity", n] => {
                let cap = num(n)?;
                self.free = cap
                    .checked_sub(self.capacity - self.free)
                    .ok_or("容量低于已占用与预留")?;
                self.capacity = cap;
                self.hive_stalled = false;
                self.pod_stalled = false;
            }
            _ => return Err("未知养殖命令或亲本不足".into()),
        }
        Ok(())
    }
}
impl System for HusbandrySystem {
    type Snapshot = HusbandrySnapshot;
    fn name(&self) -> &'static str {
        HUSBANDRY_ID
    }
    fn writes(&self) -> &[&'static str] {
        &["base:husbandry_storage"]
    }
    fn first_wake(&self) -> Wake {
        Wake::Idle
    }
    fn wake_after_command(&self, _: u64) -> Option<Wake> {
        Some(self.wake())
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        for event in self.settle(ctx.now_ms()) {
            ctx.emit(event);
        }
        ctx.changed();
        self.wake()
    }
    fn command(&mut self, now: u64, bytes: &[u8]) -> Result<Vec<u8>, String> {
        let line = std::str::from_utf8(bytes).map_err(|_| "养殖命令不是 UTF-8")?;
        let mut next = self.clone();
        next.settle(now);
        let args: Vec<_> = line.split_ascii_whitespace().collect();
        if !next.site.apply(&args)? {
            next.apply(&args)?;
        }
        next.settle(now);
        *self = next;
        Ok(vec![])
    }
    fn snapshot(&self) -> HusbandrySnapshot {
        HusbandrySnapshot {
            feed: self.trough.clone(),
            adult: self.adult.map(|i| self.rules.animals[i].id.clone()),
            medium: self.medium,
            energy: self.energy,
            progress: self.progress,
            life: self.house.life_left(),
            offspring: self.offspring.clone(),
            outputs: self.outputs.clone(),
            free: self.free,
            pen_due: self.next_pen,
            pod_stalled: self.pod_stalled,
        }
    }
    fn version(&self) -> u32 {
        3
    }
    fn save(&self) -> Vec<u8> {
        self.encode()
    }
    fn restore(&self, v: u32, b: &[u8]) -> Result<Self, String> {
        match v {
            1..=3 => self.decode(b, v),
            _ => Err("未知养殖版本".into()),
        }
    }
}
