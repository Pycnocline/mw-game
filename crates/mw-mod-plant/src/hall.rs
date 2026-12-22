//! 一间厂房的运行态：能力点、设备、出入口、洁净度与整厂生产。

use std::collections::{BTreeMap, BTreeSet};

use mw_enclosure::{Formed, RoomId};
use mw_plant_hall::{chips_per_batch, Air, Assessment, Capability};
use mw_plant_line::{Conditions, Line, Port, Res, Stock, TICK_MS};
use mw_world::BlockPos;

use crate::catalog::{Catalog, Part};
use crate::survey::Survey;
use crate::view::{HallIo, PortKind};

/// 每个进料口或出料口每秒通过量（暂定）。
pub(crate) const PORT_RATE: u64 = 64;
/// 每种产物的厂内出库缓冲（暂定）。
pub(crate) const BUFFER: u64 = 4096;
/// 过滤风量每这么多点耗一单位电（暂定）。
const AIRFLOW_PER_POWER: u64 = 1000;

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
    /// 上一刻实得电力，只用来说明停工原因；还没推进过为 `None`。
    pub power: Option<u64>,
    /// 内部形状变过，要从头清点。
    pub stale: bool,
    /// 只有几格部件（见 `edits`）或嵌套层数变过，改那几格就行。
    pub dirty: bool,
    /// 还没做完的清点；做完之前不开新批。
    pub survey: Option<Survey>,
    /// 上次汇总时没载入的一格；它载入后要再汇总一次。
    pub waiting: Option<BlockPos>,
    /// 上次汇总之后改过的部件。漏着的时候不汇总，改完又流出的格要靠它才知道变成了什么。
    pub edits: BTreeMap<BlockPos, Option<Part>>,
    /// 上次汇总到的能力点来源，区块不在场时沿用。
    pub providers: BTreeMap<BlockPos, (Capability, u64)>,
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
            power: None,
            stale: false,
            dirty: false,
            survey: None,
            waiting: None,
            edits: BTreeMap::new(),
            providers: BTreeMap::new(),
        }
    }

    /// 漏了：不再成形，洁净度清零。
    pub fn breach(&mut self, gaps: Vec<BlockPos>) {
        self.gaps = gaps;
        self.formed = None;
        self.survey = None;
        self.air.breach();
    }

    /// 终端拆掉时厂内的全部实物。读档后还没等到设备的，先按设备表接回生产状态再清点。
    pub fn dismantle(mut self, catalog: &Catalog) -> Stock {
        self.restore_line(catalog);
        self.line.dismantle()
    }

    /// 接回存档里的生产状态。设备已经拆掉的批次把投料退回库存，不丢。
    pub(crate) fn restore_line(&mut self, catalog: &Catalog) {
        let Some(bytes) = self.saved_line.take() else {
            return;
        };
        // 每种设备先临时放一台，让每一批都有工位组可回；撤掉时多出来的批次自动退料。
        let stand_in = |i: usize| [i as i32, i32::MIN, 0];
        for (i, spec) in catalog.devices.iter().enumerate() {
            let _ = self
                .line
                .add_device(stand_in(i), &spec.model, &spec.recipe, 0);
        }
        if let Err(e) = self.line.restore(&bytes) {
            eprintln!("厂房生产状态读不出，已跳过：{e}");
        }
        for i in 0..catalog.devices.len() {
            self.line.remove_device(stand_in(i));
        }
    }

    pub(crate) fn sync_devices(&mut self, catalog: &Catalog, devices: BTreeMap<BlockPos, usize>) {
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
        self.power = Some(power);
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
