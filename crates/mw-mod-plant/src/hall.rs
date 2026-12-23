//! 一间厂房的运行态：能力点、设备、出入口、洁净度与整厂生产。

use std::collections::{BTreeMap, BTreeSet};

use mw_enclosure::{Formed, RoomId};
use mw_plant_hall::{chips_per_batch, Air, Assessment, Capability};
use mw_plant_line::{Conditions, Line, Port, Res, Stock, TICK_MS};
use mw_world::{BlockId, BlockPos, Coord};

use crate::aisle::Aisles;
use crate::catalog::Catalog;
use crate::crew::Crew;
use crate::haul::{Floor, Haul, LOAD};
use crate::survey::Survey;
use crate::view::{HallIo, PortKind};
use mw_plant_parts::Rigs;

/// 每个进料口或出料口每秒通过的件数，流体按每百毫升一件折算（暂定）。
pub(crate) const PORT_RATE: u64 = LOAD;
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
    /// 能干活的设备（工位）；缺配套的不在里面，见 `rigs`。
    pub devices: BTreeMap<BlockPos, usize>,
    /// 全部设备与配套组件的方块，区块不在场时沿用。
    pub pieces: BTreeMap<BlockPos, BlockId>,
    /// 组件怎么分的组。
    pub rigs: Rigs,
    /// 玩家关掉的控制柜。
    pub off: BTreeSet<BlockPos>,
    pub open_doors: BTreeSet<BlockPos>,
    pub air: Air,
    pub line: Line,
    /// 同一间里管事的另一个终端；有它在，这个终端不管设备和出入口。
    pub yields_to: Option<BlockPos>,
    /// 厂内在路上的货。
    pub haul: Haul,
    /// 地面机器人走的过道。
    pub aisles: Aisles,
    /// 岗位上有谁。
    pub crew: Crew,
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
    pub edits: BTreeMap<BlockPos, Option<BlockId>>,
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
            pieces: BTreeMap::new(),
            rigs: Rigs::default(),
            off: BTreeSet::new(),
            open_doors: BTreeSet::new(),
            air: Air::default(),
            line: Line::new(Port::default(), Port::default(), BUFFER),
            yields_to: None,
            haul: Haul::default(),
            aisles: Aisles::default(),
            crew: Crew::default(),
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
        self.empty_out()
    }

    /// 交出厂内的全部实物，生产线清空。
    pub fn empty_out(&mut self) -> Stock {
        let mut out = self.line.dismantle();
        for (res, n) in self.haul.goods() {
            *out.entry(res).or_default() += n;
        }
        if !out.is_empty() {
            self.line = Line::new(Port::default(), Port::default(), BUFFER);
            self.haul.trips.clear();
        }
        out
    }

    /// 接回存档里的生产状态。设备已经拆掉的批次把投料退回库存，不丢。
    pub(crate) fn restore_line(&mut self, catalog: &Catalog) {
        let Some(bytes) = self.saved_line.take() else {
            return;
        };
        // 每种设备先临时放一台，让每一批都有工位组可回；撤掉时多出来的批次自动退料。
        let stand_in = |i: usize| [i as Coord, Coord::MIN, 0];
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
        if self.formed.is_none() || self.yields_to.is_some() {
            return 0;
        }
        let devices = self.line.groups().map(|(_, g)| g.devices() * g.power());
        self.filter_draw() + devices.sum::<u64>()
    }

    fn conditions(
        &self,
        catalog: &Catalog,
        checking: bool,
        power: u64,
        drained: &BTreeSet<Res>,
    ) -> Conditions {
        let mut out = Conditions {
            power: power.saturating_sub(self.filter_draw()),
            extra_ms: self.crew.extra_ms(),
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
                let Some(chips) = chips_per_batch(self.crew.graded_at(percent)) else {
                    continue;
                };
                outputs = group.nominal_outputs();
                if let Some(first) = outputs.first_mut() {
                    first.1 = u64::from(chips);
                }
            }
            let made = group.nominal_outputs();
            if made.iter().any(|(res, _)| drained.contains(res)) {
                if outputs.is_empty() {
                    outputs = made;
                }
                outputs.retain(|(res, _)| !drained.contains(res));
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
        let floor = Floor {
            catalog,
            ports: &self.ports,
            devices: &self.devices,
            speed: self.crew.cart_speed(),
            interior: self.formed.as_ref().map(|f| &f.interior),
        };
        self.haul
            .arrive(&floor, &mut self.aisles, &mut self.line, io);
        // 哪种产物在口外堵住，就只把哪种留在厂内的出库缓冲里，满了才停掉做它的设备。
        let outlets = floor.ports(PortKind::Out).count() as u64;
        self.line.output.per_second = outlets * PORT_RATE;
        let mut drained = catalog.drains.clone();
        drained.retain(|&res| {
            self.line.makes(res) && !floor.ports(PortKind::Out).any(|p| io.takes(p, res))
        });
        for res in &drained {
            self.line.ledger.ready.remove(res);
            self.line.ledger.delivered.remove(res);
        }
        let mut conditions = self.conditions(catalog, checking, power, &drained);
        let delivered = self.line.ledger.delivered.iter();
        let stuck = delivered.filter(|(r, &n)| n >= outlets * PORT_RATE * r.per_piece());
        conditions.held = stuck.map(|(&r, _)| r).collect();
        self.line.advance(TICK_MS, &conditions);
        let floor = Floor {
            catalog,
            ports: &self.ports,
            devices: &self.devices,
            speed: self.crew.cart_speed(),
            interior: self.formed.as_ref().map(|f| &f.interior),
        };
        self.haul
            .dispatch(&floor, &mut self.aisles, &mut self.line, io);
    }
}
