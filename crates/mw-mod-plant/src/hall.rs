//! 一间厂房的运行态：能力点、设备、出入口、洁净度与整厂生产。

use std::collections::{BTreeMap, BTreeSet};

use mw_enclosure::{Formed, RoomId};
use mw_plant_hall::{
    census, chips_per_batch, evaluate, Air, Assessment, Capability, Missing, Points,
};
use mw_plant_line::{Conditions, Line, Port, Res, TICK_MS};
use mw_world::{BlockAccess, BlockPos};

use crate::catalog::{Catalog, Part};

/// 出入口种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortKind {
    /// 进料。
    In,
    /// 出料。
    Out,
    /// 能量。
    Power,
}

/// 宿主对出入口实物的访问。
pub trait HallIo {
    /// 取走进料口里至多 `max` 个（件或毫升），返回取到的物料。
    fn pull(&mut self, port: BlockPos, max: u64) -> Vec<(Res, u64)>;
    /// 向出料口放货，返回实际放下的数量。
    fn push(&mut self, port: BlockPos, res: Res, n: u64) -> u64;
}

/// 每个进料口或出料口每秒通过量（暂定）。
pub(crate) const PORT_RATE: u64 = 64;
/// 每种产物的厂内出库缓冲（暂定）。
pub(crate) const BUFFER: u64 = 4096;
/// 过滤风量每这么多点耗一单位电（暂定）。
const AIRFLOW_PER_POWER: u64 = 1000;

/// 只读查询结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HallView {
    /// 终端位置。
    pub terminal: BlockPos,
    /// 是否正在重检（在制批次继续，不开新批）。
    pub checking: bool,
    /// 当前是否成形。
    pub formed: bool,
    /// 缺口坐标。
    pub gaps: Vec<BlockPos>,
    /// 缺项。
    pub missing: Vec<Missing>,
    /// 洁净度百分比。
    pub cleanliness: u8,
    /// 开工要求的洁净度。
    pub required: u8,
    /// 嵌套层数。
    pub depth: usize,
    /// 台数。
    pub devices: u64,
    /// 在制批数。
    pub busy: u64,
    /// 满载用电。
    pub demand: u64,
}

pub(crate) struct Hall {
    pub kind: usize,
    pub room: RoomId,
    pub formed: Option<Formed>,
    pub assessment: Option<Assessment>,
    pub gaps: Vec<BlockPos>,
    pub depth: usize,
    pub required: u8,
    pub ports: BTreeMap<BlockPos, PortKind>,
    pub devices: BTreeMap<BlockPos, usize>,
    pub open_doors: BTreeSet<BlockPos>,
    pub air: Air,
    pub line: Line,
    /// 读档后等设备装好再接回的生产状态。
    pub saved_line: Option<Vec<u8>>,
    /// 内部方块变过，需要重新汇总。
    pub stale: bool,
}

impl Hall {
    pub fn new(kind: usize, room: RoomId) -> Self {
        Self {
            kind,
            room,
            formed: None,
            assessment: None,
            gaps: Vec::new(),
            depth: 1,
            required: 0,
            ports: BTreeMap::new(),
            devices: BTreeMap::new(),
            open_doors: BTreeSet::new(),
            air: Air::default(),
            line: Line::new(Port::default(), Port::default(), BUFFER),
            saved_line: None,
            stale: false,
        }
    }

    /// 重新汇总能力点、设备与出入口。区块未加载时保持原状。
    pub fn survey<W: BlockAccess + ?Sized>(&mut self, world: &W, catalog: &Catalog) {
        let Some(formed) = &self.formed else {
            return;
        };
        let mut ports = BTreeMap::new();
        let mut devices = BTreeMap::new();
        let points: Points = census(&formed.interior, |pos| {
            match catalog.part(world.block(pos)?)? {
                Part::Provider {
                    capability, amount, ..
                } => return Some((capability, amount)),
                Part::Port(kind) => {
                    ports.insert(pos, kind);
                }
                Part::Device(index) => {
                    devices.insert(pos, index);
                }
                _ => {}
            }
            None::<(Capability, u64)>
        });
        self.open_doors = formed
            .doors
            .iter()
            .copied()
            .filter(|&p| {
                let part = world.block(p).and_then(|b| catalog.part(b));
                part == Some(Part::Door { open: true })
            })
            .collect();
        let Some(hall) = catalog.halls.get(self.kind) else {
            return;
        };
        self.assessment = Some(evaluate(hall, &formed.interior, &points, self.depth));
        self.sync_devices(catalog, devices);
        let count = |k| ports.values().filter(|&&v| v == k).count() as u64;
        self.line.intake.per_second = count(PortKind::In) * PORT_RATE;
        self.line.output.per_second = count(PortKind::Out) * PORT_RATE;
        self.ports = ports;
        if let Some(bytes) = self.saved_line.take() {
            if let Err(e) = self.line.restore(&bytes) {
                eprintln!("厂房生产状态读不出，已跳过：{e}");
            }
        }
        self.stale = false;
    }

    fn sync_devices(&mut self, catalog: &Catalog, devices: BTreeMap<BlockPos, usize>) {
        let key = |p: BlockPos| [p.x, p.y, p.z];
        for (&pos, index) in &self.devices {
            if devices.get(&pos) != Some(index) {
                self.line.remove_device(key(pos));
            }
        }
        for (&pos, &index) in &devices {
            if self.devices.get(&pos) == Some(&index) {
                continue;
            }
            let Some(spec) = catalog.devices.get(index) else {
                continue;
            };
            if let Err(e) = self.line.add_device(key(pos), &spec.model, &spec.recipe, 0) {
                eprintln!("厂内设备 {} 装不上：{e}", spec.model);
            }
        }
        self.devices = devices;
    }

    fn filter_draw(&self) -> u64 {
        let airflow = self.assessment.as_ref().map_or(0, |a| a.airflow);
        airflow.div_ceil(AIRFLOW_PER_POWER)
    }

    /// 满载用电：过滤加全部设备。
    pub fn demand(&self) -> u64 {
        if self.formed.is_none() {
            return 0;
        }
        let devices = self.line.groups().map(|(_, g)| g.devices() * g.power());
        self.filter_draw() + devices.sum::<u64>()
    }

    fn conditions(&self, catalog: &Catalog, checking: bool, power: u64) -> Conditions {
        let mut out = Conditions {
            power: power.saturating_sub(self.filter_draw()),
            ..Conditions::default()
        };
        let ready = !checking
            && self.formed.is_some()
            && self
                .assessment
                .as_ref()
                .is_some_and(|a| a.missing.is_empty());
        let percent = self.air.percent();
        if !ready || percent < self.required {
            return out;
        }
        for (id, group) in self.line.groups() {
            let graded = catalog
                .devices
                .iter()
                .any(|d| d.model == id.model && d.recipe.id == id.recipe && d.graded);
            let mut outputs = Vec::new();
            if graded {
                let Some(chips) = chips_per_batch(percent) else {
                    continue;
                };
                outputs = group.nominal_outputs();
                if let Some(first) = outputs.first_mut() {
                    first.1 = u64::from(chips);
                }
            }
            out.open.insert(id.clone(), outputs);
        }
        out
    }

    /// 推进一刻。`power` 是本刻实得电力。
    pub fn tick(&mut self, catalog: &Catalog, checking: bool, power: u64, io: &mut dyn HallIo) {
        if let (Some(assessment), Some(formed)) = (&self.assessment, &self.formed) {
            let powered = power >= self.filter_draw() && power > 0;
            let sealed = self.open_doors.is_empty();
            let supply = assessment.supply(&formed.interior, sealed, powered);
            self.air.advance(TICK_MS, supply);
        }
        // 进料口一刻能交的量不超过吞吐的一秒份额，余下的留在口里。
        let waiting: u64 = self.line.ledger.inbound.values().sum();
        let mut room = self.line.intake.per_second.saturating_sub(waiting);
        for (&pos, _) in self.ports.iter().filter(|(_, &k)| k == PortKind::In) {
            for (res, n) in io.pull(pos, room) {
                room = room.saturating_sub(n);
                self.line.offer(res, n);
            }
        }
        let conditions = self.conditions(catalog, checking, power);
        self.line.advance(TICK_MS, &conditions);
        let outs = self.ports.iter().filter(|(_, &k)| k == PortKind::Out);
        for (&pos, _) in outs {
            let waiting: Vec<(Res, u64)> = self
                .line
                .ledger
                .delivered
                .iter()
                .map(|(&r, &n)| (r, n))
                .collect();
            for (res, n) in waiting {
                let put = io.push(pos, res, n);
                self.line.collect(res, put);
            }
        }
    }
}
