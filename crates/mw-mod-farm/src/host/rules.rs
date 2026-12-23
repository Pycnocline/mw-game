//! 农耕宿主的规则：开垦、种植、收获、拆除与每步推进。单机与服务端共用这一份。
//! 宿主只负责把结果写回自己的世界：方块、掉落与背包。这里不碰世界的写入。

use super::book::WaterBook;
use super::crops::field_table;
use super::light::{has_adjacent_water, has_growth_light};
use super::sapling::Saplings;
use super::save::{decode, encode};
use super::site::{block_of, pos_of, rain_window, SharedSite};
use super::water::{source_changed, water_changes, Grid, WaterChanges};
use super::wild_plant::WildPlants;
use crate::{CellView, FarmModule, FarmSystem, Pos};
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

/// 拆除或收获作物方块的掉落；种类由 [`FarmHost::crop_at`] 或方块名给出。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CropDrops {
    /// 收获物件数。
    pub produce: u32,
    /// 种子件数。
    pub seeds: u32,
}

/// 构造一个空的农田系统，加载内置小麦品种表。
pub fn empty_farm(site: &SharedSite) -> FarmSystem {
    let crops = field_table();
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
    pub(super) site: SharedSite,
    pub(super) book: WaterBook,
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
        self.step_in(grid, env, events, time, &|_| true)
    }

    /// 仅推进满足 `active` 的区块里的耕地与树苗；范围外保留进度与脏标记，重新进入后继续推进。
    pub fn step_in(
        &mut self,
        grid: &dyn Grid,
        env: Env<'_>,
        events: &[WorldEvent],
        time: Interval,
        active: &dyn Fn(ChunkPos) -> bool,
    ) -> Stepped {
        let changes = water_changes(grid, events, &mut self.book.dirty);
        if time.to == time.from && self.book.dirty.is_empty() {
            return Stepped::default();
        }
        let dt_ms = time.to.saturating_sub(time.from);
        self.site.refresh_env(env.seed, env.weather, env.view);
        let before: BTreeMap<Pos, u8> = self.farm.stages().into_iter().collect();
        let mut synced = BTreeSet::new();
        for &pos in before.keys() {
            let at = block_of(pos);
            if !active(at.chunk()) {
                continue;
            }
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
        self.farm
            .advance_in(time.to, dt_ms, &|p| active(block_of(p).chunk()));
        self.site.settle();
        let born: Vec<_> = self
            .farm
            .stages()
            .into_iter()
            .filter(|(pos, _)| !before.contains_key(pos))
            .map(|(pos, _)| block_of(pos).chunk())
            .collect();
        let sync = self
            .farm
            .stages()
            .into_iter()
            .filter(|(pos, stage)| synced.contains(pos) || before.get(pos) != Some(stage))
            .map(|(pos, stage)| (block_of(pos), self.shown_stage(pos, stage)))
            .collect();
        self.book.dirty.retain(|&c| !active(c));
        // 空架上刚长出的后代还没采过水源和光照，下一步补采。
        self.book.dirty.extend(born);
        self.saplings.defer_inactive(dt_ms, |p| active(p.chunk()));
        let grow = self.saplings.step_all_in(
            time.to,
            env.seed,
            grid,
            |p| active(p.chunk()),
            |p| {
                is_raining_at(env, p, time.to)
                    || has_adjacent_water(grid, p)
                    || has_adjacent_water(grid, p.offset([0, -1, 0]))
            },
        );
        let wild_grow = self.wild_plants.due_positions(time.to, |p| {
            active(p.chunk()) && grid.chunk(p.chunk()).is_some()
        });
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
                let stage = self.cell(pos).filter(|c| c.state.is_some())?.stage;
                Some(self.shown_stage(pos_of(pos), stage))
            })
            .flatten();
        (ready, stage)
    }
}
