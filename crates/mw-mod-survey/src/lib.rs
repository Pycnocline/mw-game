//! 勘探图层接线。个人路标、名称、颜色和删除操作归地图维护，本模块只按场地键投影。
//!
//! 身份由底座传入。宿主在确认发现或开采后提交 `discover deposit|field|ruin x y z`
//! 或 `mined x y z`。探测器用 `scan 等级 x y z`，区块可见性用 `reveal 区块x 区块z 半径`。
//! `mark x y z 1|2` 写入遗迹档案给出的矿床知识等级。
//! `probe 格…` 读探岩杆前方至多 8 格（solid|water|void|ore），返回首个非岩块的内容码与距离；
//! `reset 1` 清除自己的图层；`drill 0|1` 报告矿根钻机是否在运转，连续满十分钟发 `DrillTrophy`。
//! `share 玩家号` 只把自己的勘探层合并给目标玩家，不复制地图或个人路标。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod later;
pub use later::DrillTrophy;
use mw_runtime::{BuildError, Builder, Context, Module, Persist, Reader, System, Wake, Writer};
use mw_survey::{scan, Entry, SiteKey, SiteKind, SurveySave, SurveyWorld};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// 世界勘探层标识。
pub const SURVEY_ID: &str = "base:survey";
type Source = Arc<dyn SurveyWorld + Send + Sync>;

/// 宿主可接入当前存档的矿床和田查询。未接入时仍能记录实际发现、开采和已见区域。
#[derive(Default)]
pub struct SurveyModule(Option<Source>);
impl SurveyModule {
    /// 传入只读世界查询器。田格坐标由查询器投影成方块坐标。
    pub fn with_world(source: impl SurveyWorld + Send + Sync + 'static) -> Self {
        Self(Some(Arc::new(source)))
    }
}
impl Module for SurveyModule {
    fn id(&self) -> &'static str {
        SURVEY_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("item");
        reg.ids(
            "item",
            [
                "base:survey_scroll",
                "base:tool_pick_survey",
                "base:survey_map_item",
            ]
            .map(str::to_owned),
        )?;
        reg.kind("block");
        reg.ids(
            "block",
            ["base:survey_table", "base:outcrop_generic"].map(str::to_owned),
        )?;
        b.system(SurveySystem {
            world: self.0.clone(),
            ..Default::default()
        })
    }
}

/// 本轮勘探层或可见区块已更新，地图可按玩家编号刷新。
#[derive(Clone, Copy, Debug)]
pub struct SurveyChanged {
    /// 图层的所有者。
    pub player: u64,
}

/// 只读勘探层，地图按自己的路标坐标查询，不保存路标本身。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurveySnapshot(SurveySave);
impl SurveySnapshot {
    /// 已经建立勘探层的玩家，按编号排列。不含个人路标数据。
    pub fn players(&self) -> impl Iterator<Item = u64> + '_ {
        self.0.layers.keys().copied()
    }
    /// 统计指定玩家已经发现的场地。
    pub fn count(&self, player: u64, kind: SiteKind) -> usize {
        self.0
            .layers
            .get(&player)
            .map_or(0, |layer| layer.count_at_least(kind, 1))
    }
    /// 查询一个已发现位置的等级和最后一次观测读数。
    pub fn project(&self, player: u64, key: SiteKey) -> Option<Entry> {
        self.0.layers.get(&player)?.get(&key).copied()
    }
    /// 可由地图显示为候选抽取点的矿床。
    pub fn extractors(&self, player: u64) -> Vec<SiteKey> {
        self.0
            .layers
            .get(&player)
            .map_or_else(Vec::new, |l| l.eligible_for_extractor())
    }
    /// 该玩家是否已经看过这一区块。
    pub fn seen(&self, player: u64, chunk: [i32; 2]) -> bool {
        self.0.seen.get(&player).is_some_and(|s| s.contains(chunk))
    }
    /// 导出一份勘探卷。地图路标和已见区块不随卷传递。
    pub fn scroll(&self, player: u64, now_ms: u64) -> Option<Vec<u8>> {
        Some(self.0.layers.get(&player)?.to_scroll(now_ms))
    }
}

#[derive(Default)]
struct SurveySystem {
    data: SurveySave,
    world: Option<Source>,
    changed: BTreeSet<u64>,
    drill_since: BTreeMap<u64, u64>,
    trophies: BTreeSet<u64>,
    fresh: BTreeSet<u64>,
}
fn position(nums: &[&str]) -> Result<[i64; 3], String> {
    let mut at = [0; 3];
    for (out, x) in at.iter_mut().zip(nums) {
        *out = x.parse().map_err(|_| "坐标不合法")?;
    }
    Ok(at)
}

impl System for SurveySystem {
    type Snapshot = SurveySnapshot;
    fn name(&self) -> &'static str {
        SURVEY_ID
    }
    fn writes(&self) -> &[&'static str] {
        &["base:survey_layers"]
    }
    fn first_wake(&self) -> Wake {
        Wake::Idle
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        for player in std::mem::take(&mut self.changed) {
            ctx.emit(SurveyChanged { player });
        }
        for player in std::mem::take(&mut self.fresh) {
            ctx.emit(DrillTrophy { player });
            ctx.changed();
        }
        Wake::Idle
    }
    fn command_as(&mut self, player: u64, now_ms: u64, bytes: &[u8]) -> Result<Vec<u8>, String> {
        let args: Vec<_> = std::str::from_utf8(bytes)
            .map_err(|_| "勘探命令须为文本")?
            .split_ascii_whitespace()
            .collect();
        if let Some(r) = self.later(player, now_ms, &args) {
            return r;
        }
        let mut owner = player;
        let count = match args.as_slice() {
            ["discover", kind, _, _, _] => {
                let kind = match *kind {
                    "deposit" => SiteKind::Deposit,
                    "field" => SiteKind::FluidField,
                    "ruin" => SiteKind::Ruin,
                    _ => return Err("未知场地".into()),
                };
                let key = SiteKey {
                    kind,
                    pos: position(&args[2..])?,
                };
                self.data.layers.entry(player).or_default().discover(key);
                1
            }
            ["mined", _, _, _] => {
                let key = SiteKey {
                    kind: SiteKind::Deposit,
                    pos: position(&args[1..])?,
                };
                self.data
                    .layers
                    .entry(player)
                    .or_default()
                    .on_mined(key, now_ms);
                1
            }
            ["scan", tier, _, _, _] => {
                let tier = tier
                    .parse()
                    .ok()
                    .filter(|t| (1..=3).contains(t))
                    .ok_or("探测器等级无效")?;
                let world = self.world.as_ref().ok_or("宿主没有接入场地查询器")?;
                let hits = scan(world.as_ref(), tier, position(&args[2..])?, now_ms);
                let count = hits.len() as u64;
                for (key, e) in hits {
                    self.data.layers.entry(player).or_default().record(key, e);
                }
                count
            }
            ["reveal", x, z, r] => {
                let radius = r
                    .parse()
                    .ok()
                    .filter(|r| (0..=16).contains(r))
                    .ok_or("可见范围无效")?;
                let chunk = [
                    x.parse().map_err(|_| "区块坐标无效")?,
                    z.parse().map_err(|_| "区块坐标无效")?,
                ];
                let seen = self.data.seen.entry(player).or_default();
                let before = seen.len();
                seen.mark_around(chunk, radius);
                (seen.len() - before) as u64
            }
            ["share", target] => {
                owner = target.parse().map_err(|_| "玩家编号无效")?;
                if owner == player {
                    return Err("不能向自己分享".into());
                }
                let copy = self.data.layers.get(&player).ok_or("尚未勘探")?.clone();
                self.data.layers.entry(owner).or_default().merge(&copy);
                1
            }
            _ => return Err("勘探操作无效".into()),
        };
        self.changed.insert(owner);
        Ok(count.to_le_bytes().to_vec())
    }
    fn snapshot(&self) -> SurveySnapshot {
        SurveySnapshot(self.data.clone())
    }
    fn save(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.bytes(&self.data.save_state())
            .u32(self.changed.len() as u32);
        for &id in &self.changed {
            w.u64(id);
        }
        w.u32(self.drill_since.len() as u32);
        for (&p, &t) in &self.drill_since {
            w.u64(p).u64(t);
        }
        for set in [&self.trophies, &self.fresh] {
            w.u32(set.len() as u32);
            for &p in set {
                w.u64(p);
            }
        }
        w.finish()
    }
    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != self.version() {
            return Err("未知勘探域版本".into());
        }
        let mut r = Reader::new(bytes);
        let mut data = SurveySave::default();
        data.load_state(r.bytes()?)?;
        let mut changed = BTreeSet::new();
        for _ in 0..r.u32()? {
            if !changed.insert(r.u64()?) {
                return Err("重复的勘探事件".into());
            }
        }
        let mut drill_since = BTreeMap::new();
        for _ in 0..r.u32()? {
            if drill_since.insert(r.u64()?, r.u64()?).is_some() {
                return Err("重复的钻机计时".into());
            }
        }
        let mut sets = [BTreeSet::new(), BTreeSet::new()];
        for set in &mut sets {
            for _ in 0..r.u32()? {
                if !set.insert(r.u64()?) {
                    return Err("重复的奖杯记录".into());
                }
            }
        }
        let [trophies, fresh] = sets;
        if !fresh.is_subset(&trophies) {
            return Err("待发奖杯未登记".into());
        }
        if !r.is_empty() {
            return Err("勘探域不能携带个人路标或额外数据".into());
        }
        Ok(Self {
            world: self.world.clone(),
            data,
            changed,
            drill_since,
            trophies,
            fresh,
        })
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "survey",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["survey"],
    domains: &[SURVEY_ID],
};
