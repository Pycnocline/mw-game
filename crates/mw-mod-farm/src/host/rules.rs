//! 农耕宿主的规则：开垦、种植、收获、拆除与每步推进。单机与服务端共用这一份。
//! 宿主只负责把结果写回自己的世界：方块、掉落与背包。这里不碰世界的写入。

use super::book::WaterBook;
use super::data::{
    cell_arg, crop_stage_of, FARMLAND_BLOCK, PRODUCE_WHEAT, SEED_WHEAT, WHEAT_CROP_JSON, WOODEN_HOE,
};
use super::sapling::{sapling_for_item, Saplings};
use super::save::{decode, encode};
use super::site::{block_of, pos_of, SharedSite};
use super::water::{source_changed, water_changes, Grid, WaterChanges};
use crate::{CellView, FarmModule, FarmSystem, Pos};
use mw_crops::CropTable;
use mw_runtime::local::Interval;
use mw_world::environment::{EnvironmentView, WeatherRegistry};
use mw_world::{BlockPos, ChunkPos, WorldEvent};
use std::collections::{BTreeMap, BTreeSet};

/// 一次步进或交互时宿主给出的环境读数。
#[derive(Clone, Copy)]
pub struct Env<'a> {
    /// 世界种子，决定格网气候与自然天气。
    pub seed: i64,
    /// 天气表。
    pub weather: &'a WeatherRegistry,
    /// 当前环境。
    pub view: &'a EnvironmentView,
}

/// 手持物与目标方块决定的交互种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UseKind {
    /// 木锄点泥土或草地：开垦成耕地。
    Till,
    /// 小麦种子点耕地：种下，上方须为空气。
    Plant,
    /// 点作物方块：收获。
    Harvest,
    /// 树苗点泥土或草地：种在上方。
    PlantSapling(&'static str),
}

/// 按目标方块名与手持物键名分类交互，不查农田状态。
pub fn use_kind(block: &str, held: Option<&str>) -> Option<UseKind> {
    let soil = matches!(block, "base:dirt" | "base:grass" | "base:topsoil_loam");
    if let Some(sapling) = held.and_then(sapling_for_item).filter(|_| soil) {
        return Some(UseKind::PlantSapling(sapling));
    }
    if matches!(block, "base:dirt" | "base:grass") && held == Some(WOODEN_HOE) {
        Some(UseKind::Till)
    } else if block == FARMLAND_BLOCK && held == Some(SEED_WHEAT) {
        Some(UseKind::Plant)
    } else if crop_stage_of(block).is_some() {
        Some(UseKind::Harvest)
    } else {
        None
    }
}

/// 拆除作物方块的掉落。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CropDrops {
    /// 小麦件数。
    pub produce: u32,
    /// 种子件数。
    pub seeds: u32,
}

/// 构造一个空的农田系统，加载内置小麦品种表。
pub fn empty_farm(site: &SharedSite) -> FarmSystem {
    let crops = CropTable::from_json(WHEAT_CROP_JSON).expect("内置小麦作物表有效");
    FarmModule::system_with(0, crops).with_site(std::sync::Arc::new(site.clone()))
}

/// 一帧推进后宿主要补做的事。
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Stepped {
    /// 本步是否有推进或重采样。
    pub ran: bool,
    /// 阶段变化或重采样过的植株位置，宿主按当前阶段同步作物方块。
    pub sync: Vec<(BlockPos, u8)>,
    /// 到期的树苗位置，宿主核对后长成树。
    pub grow: Vec<BlockPos>,
}

/// 农耕宿主：模块状态、现场读数与水源缓存放在一起，交互前可整体克隆成草稿。
#[derive(Clone)]
pub struct FarmHost {
    farm: FarmSystem,
    site: SharedSite,
    book: WaterBook,
    pub(super) saplings: Saplings,
}

impl Default for FarmHost {
    fn default() -> Self {
        Self::new()
    }
}

impl FarmHost {
    /// 创建空的农田宿主。
    pub fn new() -> Self {
        let site = SharedSite::new();
        Self {
            farm: empty_farm(&site),
            site,
            book: WaterBook::default(),
            saplings: Saplings::default(),
        }
    }

    /// 读入 `farm_plots` 域；没有该域则回到空状态。读入的地块要等下次采样才就绪。
    pub fn load(&mut self, bytes: Option<&[u8]>) -> Result<(), String> {
        self.book = WaterBook::default();
        self.saplings = Saplings::default();
        self.site.clear();
        let fresh = empty_farm(&self.site);
        let Some(bytes) = bytes else {
            self.farm = fresh;
            return Ok(());
        };
        let (farm, cache, saplings) = decode(bytes, &fresh)?;
        self.saplings = saplings;
        self.farm = farm;
        self.book.cache = cache;
        for pos in self.farm.cells() {
            self.book.dirty.insert(block_of(pos).chunk());
        }
        Ok(())
    }

    /// `farm_plots` 域的字节。
    pub fn save(&self) -> Vec<u8> {
        encode(&self.farm, &self.book.cache, &self.saplings)
    }

    /// 某格的耕地视图，不推进时间。
    pub fn cell(&self, pos: BlockPos) -> Option<CellView> {
        self.farm.cell_at(pos_of(pos))
    }

    /// 是否既没有耕地也没有树苗。
    pub fn is_empty(&self) -> bool {
        self.farm.cells().is_empty() && self.saplings.0.is_empty()
    }

    /// 记下种在 `pos` 的树苗；长成时被挡住的也用它推迟。
    pub fn plant_sapling(&mut self, pos: BlockPos, now: u64) {
        self.saplings.plant(pos, now);
    }

    /// 标记区块的灌溉范围可能变了（区块载入、水的增减）。
    pub fn mark_dirty(&mut self, chunk: ChunkPos) {
        self.book.dirty.insert(chunk);
    }

    fn run(&mut self, now: u64, line: String) -> bool {
        self.farm.run(now, &line).is_ok()
    }

    /// 一帧推进：先给每块地换读数，再让模块按读数结算，最后列出要同步的作物方块。
    pub fn step(
        &mut self,
        grid: &dyn Grid,
        env: Env<'_>,
        events: &[WorldEvent],
        time: Interval,
    ) -> Stepped {
        let changes = water_changes(grid, events, &mut self.book.dirty);
        if time.to == time.from && self.book.dirty.is_empty() {
            return Stepped::default();
        }
        self.site.refresh_env(env.seed, env.weather, env.view);
        let before: BTreeMap<Pos, u8> = self.farm.stages().into_iter().collect();
        let mut synced = BTreeSet::new();
        for &pos in before.keys() {
            let at = block_of(pos);
            let refresh = source_changed(at, &self.book.dirty);
            let wanted = time.to > time.from || refresh;
            let changes = refresh.then_some(&changes);
            if wanted && self.book.sample(grid, &self.site, at, time, changes) && refresh {
                synced.insert(pos);
            }
        }
        self.farm.advance(time.to);
        self.site.settle();
        let sync = self
            .farm
            .stages()
            .into_iter()
            .filter(|(pos, stage)| synced.contains(pos) || before.get(pos) != Some(stage))
            .map(|(pos, stage)| (block_of(pos), stage))
            .collect();
        self.book.dirty.clear();
        let grow = self
            .saplings
            .take_due(time.to, |p| grid.chunk(p.chunk()).is_some());
        Stepped {
            ran: true,
            sync,
            grow,
        }
    }

    /// 交互前把该格追到此刻：以空变更重采水源，再推进模块。返回 `(就绪, 该格已开始的阶段)`。
    pub fn refresh(
        &mut self,
        grid: &dyn Grid,
        env: Env<'_>,
        pos: BlockPos,
        now: u64,
    ) -> (bool, Option<u8>) {
        let time = Interval { from: now, to: now };
        self.site.refresh_env(env.seed, env.weather, env.view);
        let ready = self
            .book
            .sample(grid, &self.site, pos, time, Some(&WaterChanges::new()));
        self.farm.advance(now);
        self.site.settle();
        let stage = ready
            .then(|| {
                self.cell(pos)
                    .filter(|c| c.state.is_some())
                    .map(|c| c.stage)
            })
            .flatten();
        (ready, stage)
    }

    /// 开垦：撤销旧状态再开垦，水源缓存与读数清掉。
    pub fn till(&mut self, pos: BlockPos, now: u64) {
        self.book.cache.remove(&pos);
        self.site.forget(pos);
        let _ = self.run(now, format!("untill {}", cell_arg(pos)));
        let _ = self.run(now, format!("till {}", cell_arg(pos)));
    }

    /// 种植：宿主已把阶段 1 方块放上去并扣了种子。随后须 [`Self::refresh`] 该格。
    pub fn plant_cell(&mut self, pos: BlockPos, now: u64) {
        let arg = cell_arg(pos);
        let _ = self.run(now, format!("clear {arg}"));
        let _ = self.run(now, format!("plant {arg} base:crop_wheat"));
    }

    /// 收获：调用前须已 [`Self::refresh`] 到此刻。模块按此刻水源和降雨结算，
    /// 余量入仓后立刻取出。成功时返回小麦件数（至少 1）。
    pub fn harvest(&mut self, pos: BlockPos, now: u64) -> Option<u32> {
        self.cell(pos).filter(|c| c.state.is_some())?;
        self.farm
            .run(now, &format!("harvest {}", cell_arg(pos)))
            .ok()?;
        let stock = self.farm.output(PRODUCE_WHEAT);
        if stock > 0 {
            let _ = self.farm.run(now, &format!("take {PRODUCE_WHEAT} {stock}"));
        }
        Some((stock as u32).max(1))
    }

    /// 拆除作物方块（阶段 `stage` 来自方块名）：清除植株，成熟时多掉。
    pub fn break_crop(&mut self, crop_pos: BlockPos, stage: u8, now: u64) -> CropDrops {
        let farm_pos = crop_pos.offset([0, -1, 0]);
        let state = self.cell(farm_pos).and_then(|c| c.state);
        if state.is_some() {
            let _ = self.run(now, format!("clear {}", cell_arg(farm_pos)));
        }
        if state == Some(mw_crops::PlotState::Mature) || stage == 4 {
            CropDrops {
                produce: 2,
                seeds: 2,
            }
        } else {
            CropDrops {
                produce: 0,
                seeds: 1,
            }
        }
    }

    /// 拆除耕地：撤销耕地。返回该格原本有植株（上方的作物方块要一并移除并掉种子）。
    pub fn break_farmland(&mut self, pos: BlockPos, now: u64) -> Option<bool> {
        let cell = self.cell(pos)?;
        let _ = self.run(now, format!("untill {}", cell_arg(pos)));
        self.book.cache.remove(&pos);
        self.site.forget(pos);
        Some(cell.state.is_some())
    }
}
