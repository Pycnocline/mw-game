//! 探测器与分级视图。视图只展示玩家已取得的读数，不把当前真值替换进去。
use crate::{Entry, Layer, Reading, SiteKey, SiteKind};

pub const DETECTOR_RANGE: [i64; 3] = [48, 96, 160];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DepositInfo {
    pub key: SiteKey,
    pub main: String,
    pub comps: Vec<(String, u32)>,
    pub band: u8,
    pub remaining: u32,
    pub root: [i64; 3],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldInfo {
    pub key: SiteKey,
    pub fluid: String,
    pub reserve_permille: u32,
}

pub trait SurveyWorld {
    /// 以方块为单位的水平闭区间。
    fn deposits_in(&self, x0: i64, z0: i64, x1: i64, z1: i64) -> Vec<DepositInfo>;
    fn fields_in(&self, x0: i64, z0: i64, x1: i64, z1: i64) -> Vec<FieldInfo>;
    /// 使用田格编号作键时，适配器在这里提供田的方块坐标，保持存档键不变。
    fn field_position(&self, field: &FieldInfo) -> [i64; 3] {
        field.key.pos
    }
}

fn inside(at: [i64; 3], pos: [i64; 3], range: i64) -> bool {
    let (dx, dz) = (at[0].abs_diff(pos[0]), at[2].abs_diff(pos[2]));
    let r = range as u64;
    dx <= r && dz <= r && dx * dx + dz * dz <= r * r
}

pub fn scan(w: &dyn SurveyWorld, tier: u8, at: [i64; 3], now_ms: u64) -> Vec<(SiteKey, Entry)> {
    if !(1..=3).contains(&tier) {
        return vec![];
    }
    let radius = DETECTOR_RANGE[usize::from(tier - 1)];
    let [x, _, z] = at;
    let (x0, z0) = (x.saturating_sub(radius), z.saturating_sub(radius));
    let (x1, z1) = (x.saturating_add(radius), z.saturating_add(radius));
    let mut hits = Layer::default();
    let reading = |remaining| Entry {
        level: tier,
        reading: (tier == 3).then_some(Reading {
            remaining,
            at_ms: now_ms,
        }),
    };
    for d in w.deposits_in(x0, z0, x1, z1) {
        if d.key.kind == SiteKind::Deposit && inside(at, d.key.pos, radius) {
            hits.record(d.key, reading(d.remaining));
        }
    }
    for f in w.fields_in(x0, z0, x1, z1) {
        if f.key.kind == SiteKind::FluidField && inside(at, w.field_position(&f), radius) {
            hits.record(f.key, reading(f.reserve_permille));
        }
    }
    hits.entries.into_iter().collect()
}

impl Layer {
    pub fn scan_into(&mut self, w: &dyn SurveyWorld, tier: u8, at: [i64; 3], now_ms: u64) -> usize {
        let hits = scan(w, tier, at, now_ms);
        let n = hits.len();
        for (k, e) in hits {
            self.record(k, e);
        }
        n
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DepositView {
    pub main: Option<String>,
    pub comps: Option<Vec<(String, u32)>>,
    pub band: Option<u8>,
    pub remaining: Option<Reading>,
    pub root: Option<[i64; 3]>,
}

pub fn deposit_view(info: &DepositInfo, e: &Entry) -> Option<DepositView> {
    if !(1..=3).contains(&e.level) {
        return None;
    }
    Some(DepositView {
        main: Some(info.main.clone()),
        comps: (e.level >= 2).then(|| info.comps.clone()),
        band: (e.level >= 2).then_some(info.band),
        remaining: if e.level == 3 { e.reading } else { None },
        root: (e.level == 3).then_some(info.root),
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldView {
    pub fluid: String,
    pub reserve_permille: Option<Reading>,
}

pub fn field_view(info: &FieldInfo, e: &Entry) -> Option<FieldView> {
    (1..=3).contains(&e.level).then(|| FieldView {
        fluid: info.fluid.clone(),
        reserve_permille: if e.level == 3 { e.reading } else { None },
    })
}
