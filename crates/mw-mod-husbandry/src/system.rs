//! 生物侧单一生产账本，按到期周期结算并分发产物通知。
use crate::io::{num, Ports};
use crate::{HusbandrySnapshot, Rules, HUSBANDRY_ID};
use mw_genome::{Gene, Genome};
use mw_husbandry::{Hive, HiveEvent, Pen, PenEvent, Pod, Queen, Trough};
use mw_runtime::{Context, System, Wake};
use std::{collections::BTreeMap, sync::Arc};
/// 仅通知已入库的产物。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Produced(pub String, pub u32);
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
    pub(super) apiary: crate::Apiary,
    pub(super) frames: crate::Frames,
    pub(super) herds: crate::Herds,
}
impl HusbandrySystem {
    /// 在刚装载的区块里补放野生牲畜群。
    pub(crate) fn populate_herds(
        &mut self,
        chunks: &std::collections::BTreeSet<mw_world::ChunkPos>,
        host: &mut dyn crate::PastureHost,
    ) {
        self.herds.populate(chunks, host);
    }
    pub(super) fn wake(&self) -> Wake {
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
        let apiary = self.apiary.wake(self.now, self.rules.bees.cycle_ms);
        let frame = self.frames.next_expiry(self.now);
        [hive, pod, self.next_pen, apiary, frame]
            .into_iter()
            .flatten()
            .filter(|&t| t > self.now)
            .min()
            .map_or(Wake::Idle, Wake::At)
    }
    pub(super) fn settle(&mut self, now: u64) -> Vec<Produced> {
        let mut io = Ports {
            site: self.site.clone(),
            free: self.free.into(),
            power: self.power,
            medium: self.medium,
        };
        let mut goods = vec![];
        let (bees, extra) = self.advance_house(now, &io);
        goods.extend(extra);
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
        let apiary = self.settle_apiary(now, &io);
        goods.extend(apiary);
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
    pub(super) fn parent(&self, name: &str) -> Result<Genome, String> {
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
                self.fit_life(self.now);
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
                self.fit_life(self.now);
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
        let mut out = vec![];
        if let Some(bytes) = next.apply_bees(&args)? {
            out = bytes;
        } else if !next.site.apply(&args)?
            && !next.apply_apiary(&args)?
            && !next.apply_frame(&args)?
        {
            next.apply(&args)?;
        }
        next.settle(now);
        *self = next;
        Ok(out)
    }
    fn snapshot(&self) -> HusbandrySnapshot {
        HusbandrySnapshot {
            feed: self.trough.clone(),
            adult: self.adult.map(|i| self.rules.animals[i].id.clone()),
            medium: self.medium,
            energy: self.energy,
            progress: self.progress,
            frames: self.frames.ids(self.now),
            industrial: false, // 站点宿主按箱型改写
            life: self.house.life_left(),
            offspring: self.offspring.clone(),
            outputs: self.outputs.clone(),
            free: self.free,
            pen_due: self.next_pen,
            pod_stalled: self.pod_stalled,
            apiary: self.apiary.readout(),
        }
    }
    fn version(&self) -> u32 {
        6
    }
    fn save(&self) -> Vec<u8> {
        self.encode()
    }
    fn restore(&self, v: u32, b: &[u8]) -> Result<Self, String> {
        match v {
            1..=6 => self.decode(b, v),
            _ => Err("未知养殖版本".into()),
        }
    }
}
