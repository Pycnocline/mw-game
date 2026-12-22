//! 世界读写泵：把站点排在请求箱里的世界读写（见 `mw_runtime::sites::world_link`）交给世界执行，
//! 再用普通站点命令把结果答复回去。单机直接接世界，服务端把 [`WorldAccess`] 接到自己的授权与交接日志，
//! 站点代码两边相同。

use crate::SiteHost;
use mw_runtime::sites::world_link::{
    collect, CollectRequests, RainAware, WorldRequest, WorldRequests,
};
use mw_runtime::sites::SiteViews;
use mw_world::{
    BlockAccess, BlockId, BlockPos, BlockRegistry, Precipitation, PrecipitationAt, Registry, World,
};
use std::collections::BTreeMap;

/// 一次世界泵最多跑几轮：读答复后站点可能立刻排写请求或下一条读请求。
const MAX_ROUNDS: usize = 160;

/// 宿主给泵的世界读写口。方块用名字表示，站点不认识编号。
pub trait WorldAccess {
    /// 读一格的方块名；区块没载入时返回 `None`。
    fn block_name(&self, pos: BlockPos) -> Option<String>;
    /// 把一格换成指定方块；方块名不存在或格子不可写时返回 `false`。
    fn set_block(&mut self, pos: BlockPos, name: &str) -> bool;
}

/// 一个登记了世界读取的站点模块：宿主每次喂世界事件后自动答复它的请求。
pub(crate) struct Watch {
    pump: fn(&mut SiteHost, &str, &mut dyn WorldAccess) -> usize,
    target: &'static str,
    names: Vec<(BlockId, &'static str)>,
}

/// 一个会改世界的站点模块：请求由宿主带着可写的世界口来取。
pub(crate) type Writer = (
    fn(&mut SiteHost, &str, &mut dyn WorldAccess) -> usize,
    &'static str,
);

/// 一个关心天气的站点模块。
pub(crate) type RainWatch = (fn(&mut SiteHost, &str, bool), &'static str);

fn tell_rain<V: RainAware + Send + Sync + 'static>(
    host: &mut SiteHost,
    target: &str,
    raining: bool,
) {
    let at = host.precipitation_at.clone();
    let wet = |p: BlockPos| raining && at.as_ref().is_none_or(|at| at(p) == Precipitation::Rain);
    let stale: Vec<BlockPos> = match host.snapshot::<SiteViews<V>>() {
        Some(views) => views
            .iter()
            .map(|(p, v)| (BlockPos::new(p.x, p.y, p.z), v.rain_seen()))
            .filter(|&(p, seen)| seen.is_some_and(|seen| seen != wet(p)))
            .map(|(p, _)| p)
            .collect(),
        None => return,
    };
    for pos in stale {
        if let Err(e) = host.command(target, "rain", pos, &u8::from(wet(pos)).to_string()) {
            eprintln!("天气通知失败：{e}");
        }
    }
}

/// 只读的世界口：只认得出登记时给的方块，别的写 `other`，没载入返回 `None`。
struct ReadOnly<'a> {
    world: &'a World,
    names: &'a [(BlockId, &'static str)],
}

impl WorldAccess for ReadOnly<'_> {
    fn block_name(&self, pos: BlockPos) -> Option<String> {
        let id = self.world.block(pos)?;
        let name = self.names.iter().find(|(b, _)| *b == id);
        Some(name.map_or("other", |n| n.1).into())
    }
    fn set_block(&mut self, _: BlockPos, _: &str) -> bool {
        false
    }
}

impl SiteHost {
    /// 登记只读世界请求：`target` 站点（视图类型 `V`）要认得出 `blocks` 里的方块。
    /// 写请求一律答复失败；要改世界的模块由宿主用 [`Self::pump_world`] 接自己的授权路径。
    pub fn watch_world<V: WorldRequests + Send + Sync + 'static>(
        &mut self,
        target: &'static str,
        blocks: &[&'static str],
        registry: &Registry,
    ) {
        let names = blocks
            .iter()
            .filter_map(|&n| Some((registry.lookup(n)?, n)))
            .collect();
        self.watches.push(Watch {
            pump: Self::pump_world::<V>,
            target,
            names,
        });
    }

    /// 登记会改世界的站点模块（视图类型 `V`）。它的请求不在喂事件时处理，
    /// 要等宿主调用 [`Self::pump_writers`] 给出可写的世界口。没有可写口的宿主里请求一直挂着。
    pub fn watch_writes<V: WorldRequests + Send + Sync + 'static>(&mut self, target: &'static str) {
        self.writers.push((Self::pump_world::<V>, target));
    }

    /// 执行所有会改世界的站点当前挂着的请求，返回处理的请求数。宿主在推进之后调用。
    pub fn pump_writers(&mut self, world: &mut dyn WorldAccess) -> usize {
        let writers = self.writers.clone();
        writers
            .into_iter()
            .map(|(pump, target)| pump(self, target, world))
            .sum()
    }

    /// 登记关心天气的站点模块：之后 [`Self::set_raining`] 的状态在喂世界事件时告诉它。
    pub fn watch_rain<V: RainAware + Send + Sync + 'static>(&mut self, target: &'static str) {
        self.rain_watches.push((tell_rain::<V>, target));
    }

    /// 登记各地区下什么：集雨桶只在下雨的地方接水。
    pub fn set_precipitation_at(&mut self, at: PrecipitationAt) {
        self.precipitation_at = Some(at);
    }

    /// 宿主每刻报告当前是否下雨。
    pub fn set_raining(&mut self, raining: bool) {
        self.raining = raining;
    }

    pub(crate) fn pump_watched(&mut self, world: &World) {
        for i in 0..self.rain_watches.len() {
            let (tell, target) = self.rain_watches[i];
            tell(self, target, self.raining);
        }
        let watches = std::mem::take(&mut self.watches);
        for w in &watches {
            let mut access = ReadOnly {
                world,
                names: &w.names,
            };
            (w.pump)(self, w.target, &mut access);
        }
        self.watches = watches;
    }

    /// 登记哪些站点要读写世界；[`SiteHost::run_world`] 按这个顺序泵它们。
    pub fn set_world_sites(&mut self, sites: Vec<(&'static str, CollectRequests)>) {
        self.world.sites = sites;
    }

    /// 执行 `target` 站点（视图类型 `V`）当前挂着的世界请求并答复一轮，返回处理的请求数。
    pub fn pump_world<V: WorldRequests + Send + Sync + 'static>(
        &mut self,
        target: &str,
        world: &mut dyn WorldAccess,
    ) -> usize {
        self.pump(target, collect::<V>, world)
    }

    /// 泵全部登记的站点，直到没有请求（或到轮数上限），返回要写进世界的方块改动，按执行顺序。
    ///
    /// 只读世界：改动先记在覆盖层里（后续读得到），由调用方按各自的落地方式写入
    /// （单机直接写，服务端先写交接日志）。
    pub fn run_world(&mut self, world: &World) -> Vec<(BlockPos, BlockId)> {
        let mut access = Overlay {
            world,
            names: std::mem::take(&mut self.world.blocks),
            edits: Vec::new(),
            seen: BTreeMap::new(),
        };
        for _ in 0..MAX_ROUNDS {
            let mut done = 0;
            for (target, requests) in self.world.sites.clone() {
                done += self.pump(target, requests, &mut access);
            }
            if done == 0 {
                break;
            }
        }
        self.world.blocks = access.names;
        access.edits
    }

    /// 顺序固定：站点位置升序、编号升序，所以同样的世界与请求在单机与服务端结果相同。
    /// 答复命令失败（例如站点已被拆）时不再重试，请求随站点消失。
    fn pump(
        &mut self,
        target: &str,
        requests: CollectRequests,
        world: &mut dyn WorldAccess,
    ) -> usize {
        let mut done = 0;
        for (pos, requests) in requests(self.sim()) {
            let pos = BlockPos::new(pos.x, pos.y, pos.z);
            for request in requests {
                let (op, args) = match request {
                    WorldRequest::Read { id, offsets } => {
                        let names: Vec<String> = offsets
                            .iter()
                            .map(|o| {
                                world
                                    .block_name(pos.offset(*o))
                                    .unwrap_or_else(|| "?".into())
                            })
                            .collect();
                        ("world", format!("{id} {}", names.join(" ")))
                    }
                    WorldRequest::Write {
                        id,
                        offset,
                        block,
                        expect,
                    } => {
                        let at = pos.offset(offset);
                        let matches = expect
                            .as_deref()
                            .is_none_or(|e| world.block_name(at).as_deref() == Some(e));
                        let ok = matches && world.set_block(at, &block);
                        ("done", format!("{id} {}", u8::from(ok)))
                    }
                };
                if let Err(e) = self.command(target, op, pos, &args) {
                    eprintln!("世界请求答复失败：{e}");
                }
                done += 1;
            }
        }
        done
    }
}

/// 世界泵的状态：方块名按编号排列，加要读写世界的站点。
pub(crate) struct WorldState {
    blocks: Vec<String>,
    sites: Vec<(&'static str, CollectRequests)>,
}

impl WorldState {
    pub(crate) fn new(registry: &Registry) -> Self {
        Self {
            blocks: (0..registry.len() as u32)
                .filter_map(|i| Some(registry.def(BlockId(i))?.name.clone()))
                .collect(),
            sites: Vec::new(),
        }
    }
}

/// 只读世界上的写缓冲。
struct Overlay<'a> {
    world: &'a World,
    names: Vec<String>,
    edits: Vec<(BlockPos, BlockId)>,
    seen: BTreeMap<BlockPos, BlockId>,
}

impl WorldAccess for Overlay<'_> {
    fn block_name(&self, pos: BlockPos) -> Option<String> {
        let id = self
            .seen
            .get(&pos)
            .copied()
            .or_else(|| self.world.block(pos))?;
        self.names.get(id.0 as usize).cloned()
    }

    fn set_block(&mut self, pos: BlockPos, name: &str) -> bool {
        if self.world.block(pos).is_none() {
            return false;
        }
        let Some(id) = self.names.iter().position(|n| n == name) else {
            return false;
        };
        let id = BlockId(id as u32);
        self.seen.insert(pos, id);
        self.edits.push((pos, id));
        true
    }
}

impl crate::FactoryState {
    /// 宿主每刻报告天气：集雨桶和光伏都按所在地区算。
    pub fn report_weather(&mut self, raining: bool, at: PrecipitationAt) {
        if let Some(sites) = &mut self.sites {
            sites.set_raining(raining);
            sites.set_precipitation_at(at.clone());
        }
        self.industry.shop.factory.set_weather(raining, at);
    }
}
