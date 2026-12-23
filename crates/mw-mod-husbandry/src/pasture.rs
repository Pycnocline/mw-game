//! 牧场：按饲槽坐标索引的多畜栏，沿用单机玩法的规则与单位。
use crate::host::{PastureHost, PenPos, Stray};
use mw_genome::Capacity;
use mw_husbandry::{AnimalDef, Pen, PenEvent, Trough};
use mw_runtime::Coord;
use std::collections::{BTreeMap, BTreeSet};

/// 牧场物种稳定名称，下标即 `Pen` 内的物种号，顺序不得变动。
pub const PASTURE_SPECIES: [&str; 3] = [
    "base:animal_dairy",
    "base:animal_fowl",
    "base:animal_fleece",
];
/// 饲料物品键。
pub const FODDER: &str = "fodder";
/// 喂一份饲料补入饲槽的微份。
pub const FODDER_UNIT_MICRO: u32 = 2_000;
/// 畜栏格数。
pub const PEN_CELLS: u32 = 32;
/// 生物绑定到饲槽的最大距离，毫米。
pub const BIND_RADIUS_MM: i64 = 16_000;

/// 一个饲槽对应的畜栏运行态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PenEntry {
    /// 畜栏居民与进度。
    pub pen: Pen,
    /// 饲槽余量。
    pub trough: Trough,
    /// 已绑定的生物编号。
    pub actors: BTreeSet<u64>,
    /// 暂存的产出。
    pub produced: BTreeMap<String, u32>,
}

impl PenEntry {
    fn empty() -> Self {
        Self {
            pen: Pen::new(PEN_CELLS),
            trough: Trough::default(),
            actors: BTreeSet::new(),
            produced: BTreeMap::new(),
        }
    }
}

/// 牧场规则表，下标与 [`PASTURE_SPECIES`] 一致。
pub fn pasture_defs() -> Vec<AnimalDef> {
    let def =
        |id: &str, cycle_ms, feed_micro, item: &str, qty, gestation_ms, juvenile_ms| AnimalDef {
            id: id.into(),
            cycle_ms,
            feed_item: FODDER.into(),
            feed_micro,
            products: vec![(item.into(), qty)],
            gestation_ms,
            juvenile_ms,
            cull: Vec::new(),
        };
    vec![
        def("dairy", 10_000, 1_000, "milk", 1_000, 8_000, 6_000),
        def("fowl", 8_000, 500, "egg", 1_000, 6_000, 4_000),
        def("fleece", 12_000, 1_000, "fleece", 2_000, 8_000, 6_000),
    ]
}

/// 物种名对应的下标。
pub fn species_index(name: &str) -> Option<u16> {
    PASTURE_SPECIES
        .iter()
        .position(|s| *s == name)
        .map(|i| i as u16)
}

fn dist_sq_mm(pos: PenPos, mm: [Coord; 3]) -> i64 {
    // 隔着大半个世界的两点平方会溢出，封顶即可，仍远大于任何活动半径。
    let d = |p: Coord, off: i64, v: Coord| i64::from(v) - (i64::from(p) * 1_000 + off);
    let (dx, dy, dz) = (
        d(pos[0], 500, mm[0]),
        d(pos[1], 0, mm[1]),
        d(pos[2], 500, mm[2]),
    );
    dx.saturating_mul(dx)
        .saturating_add(dy.saturating_mul(dy))
        .saturating_add(dz.saturating_mul(dz))
}

/// 牧场全部畜栏与个体畜牧状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pasture {
    pub(crate) pens: BTreeMap<PenPos, PenEntry>,
    pub(crate) livestock: crate::Livestock,
    defs: Vec<AnimalDef>,
}

impl Default for Pasture {
    fn default() -> Self {
        Self::new()
    }
}

impl crate::HusbandrySystem {
    /// 按饲槽坐标索引的牧场。
    pub fn pasture(&self) -> &Pasture {
        &self.pasture
    }
    /// 宿主驱动牧场的可写入口。
    pub fn pasture_mut(&mut self) -> &mut Pasture {
        &mut self.pasture
    }
    /// 不经运行内核的宿主存档：外层 `u32` 版本后接系统载荷，是唯一的写编码。
    pub fn to_domain(&self) -> Vec<u8> {
        use mw_runtime::System;
        let mut out = self.version().to_le_bytes().to_vec();
        out.extend(self.save());
        out
    }
    /// 读 [`Self::to_domain`] 的字节，按外层版本分派到各版本读取器。
    pub fn from_domain(&self, bytes: &[u8]) -> Result<Self, String> {
        use mw_runtime::System;
        let (head, body) = bytes.split_first_chunk::<4>().ok_or("养殖域过短")?;
        self.restore(u32::from_le_bytes(*head), body)
    }
}

impl Pasture {
    /// 空牧场。
    pub fn new() -> Self {
        Self {
            pens: BTreeMap::new(),
            livestock: crate::Livestock::default(),
            defs: pasture_defs(),
        }
    }
    /// 全部已归属畜栏的生物编号。
    pub(crate) fn penned_ids(&self) -> BTreeSet<u64> {
        self.pens
            .values()
            .flat_map(|e| e.actors.iter().copied())
            .collect()
    }
    /// 移除生物的个体状态及畜栏绑定。
    pub fn remove_actor(&mut self, actor_id: u64) {
        self.livestock.remove(actor_id);
        for entry in self.pens.values_mut() {
            entry.actors.remove(&actor_id);
        }
    }
    /// 推进全部个体畜牧状态（过期、配对繁殖、散养产蛋）。
    pub(crate) fn advance_livestock(&mut self, now_ms: u64, host: &mut dyn PastureHost) {
        let penned = self.penned_ids();
        self.livestock.advance(now_ms, &penned, host);
    }
    /// 全部畜栏，按坐标有序。
    pub fn pens(&self) -> &BTreeMap<PenPos, PenEntry> {
        &self.pens
    }
    /// 指定饲槽的畜栏。
    pub fn pen(&self, pos: PenPos) -> Option<&PenEntry> {
        self.pens.get(&pos)
    }
    /// 放置饲槽后建立畜栏，已存在则原样保留。
    pub fn ensure(&mut self, pos: PenPos) -> &mut PenEntry {
        self.pens.entry(pos).or_insert_with(PenEntry::empty)
    }
    /// 拆除饲槽，返回其畜栏供宿主处理遗留产出。
    pub fn remove(&mut self, pos: PenPos) -> Option<PenEntry> {
        self.pens.remove(&pos)
    }
    /// 取走暂存产出。
    pub fn take_produced(&mut self, pos: PenPos) -> BTreeMap<String, u32> {
        self.pens
            .get_mut(&pos)
            .map(|e| std::mem::take(&mut e.produced))
            .unwrap_or_default()
    }
    /// 为每个物种尝试开始繁殖，有任何一个开始即返回 true。
    pub fn try_breed(&mut self, pos: PenPos, now_ms: u64) -> bool {
        let defs = &self.defs;
        let Some(e) = self.pens.get_mut(&pos) else {
            return false;
        };
        let mut started = false;
        for species in 0..defs.len() as u16 {
            started |= e
                .pen
                .start_breeding(species, now_ms, defs, &mut e.trough)
                .is_ok();
        }
        started
    }
    /// 放入一份饲料，尝试繁殖并推进到当前时刻。
    pub fn add_fodder(&mut self, pos: PenPos, now_ms: u64, host: &mut dyn PastureHost) {
        *self.ensure(pos).trough.0.entry(FODDER.into()).or_default() += FODDER_UNIT_MICRO;
        self.try_breed(pos, now_ms);
        self.advance_pen(pos, now_ms, host);
    }
    /// 把未归属的生物绑定到最近、已加载且有空位的畜栏。
    pub fn bind(&mut self, now_ms: u64, host: &dyn PastureHost) {
        if self.pens.is_empty() {
            return;
        }
        let strays: Vec<Stray> = host
            .strays()
            .into_iter()
            .filter(|s| !self.pens.values().any(|p| p.actors.contains(&s.id)))
            .collect();
        let max_sq = BIND_RADIUS_MM * BIND_RADIUS_MM;
        for s in strays {
            let Some(species) = species_index(&s.species) else {
                continue;
            };
            let best = self
                .pens
                .iter()
                .filter(|(pos, e)| {
                    host.loaded(**pos)
                        && e.pen.occupied() < e.pen.capacity()
                        && dist_sq_mm(**pos, s.pos_mm) <= max_sq
                })
                .min_by_key(|(pos, _)| dist_sq_mm(**pos, s.pos_mm))
                .map(|(pos, _)| *pos);
            if let Some(e) = best.and_then(|p| self.pens.get_mut(&p)) {
                if e.pen.add_adult(species, now_ms).is_ok() {
                    e.actors.insert(s.id);
                }
            }
        }
    }
    /// 推进一个畜栏到 `now_ms`：累计产出、生成新生物，宿主允许时掉落产出。
    pub fn advance_pen(&mut self, pos: PenPos, now_ms: u64, host: &mut dyn PastureHost) {
        let defs = &self.defs;
        let Some(e) = self.pens.get_mut(&pos) else {
            return;
        };
        let mut born = Vec::new();
        let events = e
            .pen
            .advance_to(now_ms, defs, &mut e.trough, 100, &Capacity(u32::MAX));
        for ev in events {
            match ev {
                PenEvent::Produced { item, n, .. } => *e.produced.entry(item).or_default() += n,
                PenEvent::Born { species, .. } => {
                    let Some(name) = PASTURE_SPECIES.get(species as usize) else {
                        continue;
                    };
                    let at = [pos[0] * 1_000 + 1_500, pos[1] * 1_000, pos[2] * 1_000 + 500];
                    if let Some(id) = host.spawn(name, at) {
                        e.actors.insert(id);
                        let juvenile_ms = defs.get(species as usize).map_or(0, |d| d.juvenile_ms);
                        born.push((id, juvenile_ms));
                    }
                }
                PenEvent::Paused { .. } | PenEvent::Matured { .. } => {}
            }
        }
        if host.auto_collect() {
            for (item, n) in std::mem::take(&mut e.produced) {
                host.drop_item([pos[0], pos[1] + 1, pos[2]], &item, n);
            }
        }
        for (id, juvenile_ms) in born {
            self.livestock.register_juvenile(id, now_ms, juvenile_ms);
        }
    }
}
