//! 农耕宿主的规则：开垦、种植、收获、拆除与每步推进。单机与服务端共用这一份。
//! 宿主只负责把结果写回自己的世界：方块、掉落与背包。这里不碰世界的写入。

use super::book::WaterBook;
use super::data::{cell_arg, PRODUCE_WHEAT, WHEAT_CROP_JSON};
use super::light::{has_adjacent_water, has_growth_light};
use super::sapling::Saplings;
use super::save::{decode, encode};
use super::site::{block_of, pos_of, rain_window, SharedSite};
use super::water::{source_changed, water_changes, Grid, WaterChanges};
use super::wild_plant::WildPlants;
use crate::{CellView, FarmModule, FarmSystem, Pos};
use mw_crops::CropTable;
use mw_runtime::local::Interval;
use mw_world::environment::{EnvironmentView, WeatherRegistry};
use mw_world::{BlockPos, ChunkPos, Precipitation, WorldEvent};
use mw_worldgen::water_tone::precipitation_at;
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

/// 拆除或收获作物方块的掉落。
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
    /// 到期的树苗位置与种植时刻（作为树形变化盐值），宿主核对后长成树。
    pub grow: Vec<(BlockPos, u64)>,
    /// 到期的自然植物根部位置，宿主调用 [`FarmHost::wild_step`] 核对并生长。
    pub wild_grow: Vec<BlockPos>,
}

/// 农耕宿主：模块状态、现场读数与水源缓存放在一起，交互前可整体克隆成草稿。
#[derive(Clone)]
pub struct FarmHost {
    pub(super) farm: FarmSystem,
    site: SharedSite,
    book: WaterBook,
    pub(super) saplings: Saplings,
    pub(super) wild_plants: WildPlants,
}

impl Default for FarmHost {
    fn default() -> Self {
        Self::new()
    }
}

fn is_raining_at(env: Env<'_>, pos: BlockPos, now: u64) -> bool {
    let kind = precipitation_at(env.seed, i64::from(pos.x), i64::from(pos.z));
    if kind.at_height(pos.y) != Precipitation::Rain {
        return false;
    }
    rain_window(env.weather, env.seed, env.view, now).0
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
            wild_plants: WildPlants::default(),
        }
    }

    /// 读入 `farm_plots` 域；没有该域则回到空状态。读入的地块要等下次采样才就绪。
    pub fn load(&mut self, bytes: Option<&[u8]>) -> Result<(), String> {
        self.book = WaterBook::default();
        self.saplings = Saplings::default();
        self.wild_plants = WildPlants::default();
        self.site.clear();
        let fresh = empty_farm(&self.site);
        let Some(bytes) = bytes else {
            self.farm = fresh;
            return Ok(());
        };
        let (farm, cache, saplings, wild_plants) = decode(bytes, &fresh)?;
        self.saplings = saplings;
        self.wild_plants = wild_plants;
        self.farm = farm;
        self.book.cache = cache;
        for pos in self.farm.cells() {
            self.book.dirty.insert(block_of(pos).chunk());
        }
        Ok(())
    }

    /// `farm_plots` 域的字节。
    pub fn save(&self) -> Vec<u8> {
        encode(
            &self.farm,
            &self.book.cache,
            &self.saplings,
            &self.wild_plants,
        )
    }

    /// 某格的耕地视图，不推进时间。
    pub fn cell(&self, pos: BlockPos) -> Option<CellView> {
        self.farm.cell_at(pos_of(pos))
    }

    /// 是否既没有耕地，也没有树苗或自然植物。
    pub fn is_empty(&self) -> bool {
        self.farm.cells().is_empty() && self.saplings.0.is_empty() && self.wild_plants.0.is_empty()
    }

    /// 标记区块的灌溉范围可能变了（区块载入、水的增减）。
    pub fn mark_dirty(&mut self, chunk: ChunkPos) {
        self.book.dirty.insert(chunk);
    }

    pub(super) fn run(&mut self, now: u64, line: String) -> bool {
        self.farm.run(now, &line).is_ok()
    }

    /// 一帧推进：采样水源与光照、推进农田/树苗，并列出到期自然植物。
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
            let crop_pos = at.offset([0, 1, 0]);
            if wanted && grid.chunk(crop_pos.chunk()).is_some() {
                self.site.set_lit(at, has_growth_light(grid, crop_pos));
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
        let grow = self.saplings.step_all(time.to, env.seed, grid, |p| {
            is_raining_at(env, p, time.to)
                || has_adjacent_water(grid, p)
                || has_adjacent_water(grid, p.offset([0, -1, 0]))
        });
        let wild_grow = self
            .wild_plants
            .due_positions(time.to, |p| grid.chunk(p.chunk()).is_some());
        Stepped {
            ran: true,
            sync,
            grow,
            wild_grow,
        }
    }

    /// 交互前把该格追到此刻：以空变更重采水源与光照，再推进模块。返回 `(就绪, 该格已开始的阶段)`。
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
        let crop_pos = pos.offset([0, 1, 0]);
        if grid.chunk(crop_pos.chunk()).is_some() {
            self.site.set_lit(pos, has_growth_light(grid, crop_pos));
        }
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

    /// 堆肥：种着作物且养分不满时补四分之一。返回是否用掉了一份。
    pub fn feed(&mut self, pos: BlockPos, now: u64) -> bool {
        let hungry = self
            .cell(pos)
            .is_some_and(|c| c.state.is_some() && c.nutrient < 100);
        hungry && self.run(now, format!("feed {}", cell_arg(pos)))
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
