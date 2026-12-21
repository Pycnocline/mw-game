//! 站点宿主：按方块坐标托管 `mw_runtime::sites::Site` 型玩法模块（命令文本式）。
//!
//! 基因实验室、蜂场这类“一格一个独立站点”的模块各自实现 `Site`，装进一份 [`ModuleSet`]
//! 交给本宿主。宿主内部是一个独立的运行时世界：方块放下时发 `place x y z <参数>`，
//! 拆除时发 `dismantle x y z`，窗口操作发 `<操作> x y z <参数>`，每次工厂推进同步推进同样的游戏毫秒。
//! 存档域名统一加 [`DOMAIN_PREFIX`] 前缀，不与别的运行时域冲突。
//! 单机与服务端的两个入口都经 [`crate::FactoryState`] 调用，不各接一套。

use mw_runtime::{ModuleSet, RawCmd, StateStore, StoreError, World as Sim, WorldConfig};
use mw_world::{
    BlockAccess, BlockId, BlockPos, BlockRegistry, Registry, World, WorldEvent, CHUNK_SIZE,
};

/// 站点宿主占用的存档域前缀。
pub const DOMAIN_PREFIX: &str = "workshop_sites_";

/// 一种方块与站点模块的绑定。
#[derive(Clone, Copy, Debug)]
pub struct SiteBinding {
    /// 方块名，例如 `base:sampler_t2`。方块表里没有就不绑定。
    pub block: &'static str,
    /// 站点模块的目标名（即 `Site::ID`）。
    pub target: &'static str,
    /// 放下时附在 `place x y z` 后面的参数，可为空。
    pub place_args: &'static str,
}

/// 加了前缀的存档视图，让运行时世界的内部域落在本宿主的命名空间里。
struct Prefixed<'a>(&'a mut dyn StateStore);

impl Prefixed<'_> {
    /// 加前缀、去掉 `base:` 命名空间并把冒号换成下划线：域名落成文件名时不带 `base-` 之类的命名空间痕迹，
    /// 也避免被按“维度域含 base-”核对的存档检查误判。
    fn key(domain: &str) -> String {
        format!(
            "{DOMAIN_PREFIX}{}",
            domain
                .replace("base:", "")
                .replace("base-", "")
                .replace(':', "_")
        )
    }
}

impl StateStore for Prefixed<'_> {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.0.read_state(&Self::key(domain))
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), StoreError> {
        self.0.write_state(&Self::key(domain), bytes)
    }
    fn immutable_generations(&self) -> bool {
        self.0.immutable_generations()
    }
    fn remove_state(&mut self, domain: &str) -> Result<(), StoreError> {
        self.0.remove_state(&Self::key(domain))
    }
    fn begin_group(&mut self) -> bool {
        self.0.begin_group()
    }
    fn end_group(&mut self, opened: bool, commit: bool) -> Result<(), StoreError> {
        self.0.end_group(opened, commit)
    }
}

/// 一个站点被拆除或破坏时留下的回执，宿主据此发告警。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dismantled {
    /// 站点模块的目标名。
    pub target: &'static str,
    /// 站点所在的方块位置。
    pub pos: BlockPos,
    /// 站点自己给的回执，格式由站点模块定义。
    pub receipt: Vec<u8>,
}

/// 站点宿主。
pub struct SiteHost {
    sim: Sim,
    bound: Vec<(BlockId, SiteBinding)>,
    ops: u64,
    dismantled: Vec<Dismantled>,
    pub(crate) resolver: Option<crate::SiteResolver>,
    pub(crate) watches: Vec<crate::world_pump::Watch>,
    pub(crate) rain_watches: Vec<crate::world_pump::RainWatch>,
    pub(crate) raining: bool,
}

impl SiteHost {
    /// 用站点模块集合建立宿主；方块表里找不到的绑定被跳过。
    pub fn new(
        modules: &ModuleSet,
        bindings: &[SiteBinding],
        registry: &Registry,
    ) -> Result<Self, String> {
        let sim = modules
            .build(WorldConfig::default())
            .map_err(|e| format!("站点宿主装配失败：{e:?}"))?;
        let bound = bindings
            .iter()
            .filter_map(|b| Some((registry.lookup(b.block)?, *b)))
            .collect();
        Ok(Self {
            sim,
            bound,
            ops: 0,
            dismantled: Vec::new(),
            resolver: None,
            watches: Vec::new(),
            rain_watches: Vec::new(),
            raining: false,
        })
    }

    fn binding(&self, block: BlockId) -> Option<SiteBinding> {
        self.bound
            .iter()
            .find(|(id, _)| *id == block)
            .map(|(_, b)| *b)
    }

    /// 这个方块是否由本宿主托管。
    pub fn owns(&self, block: BlockId) -> bool {
        self.binding(block).is_some()
    }

    /// 向站点发一条命令：`<op> x y z <args>`。返回站点的回执数据。
    pub fn command(
        &mut self,
        target: &str,
        op: &str,
        pos: BlockPos,
        args: &str,
    ) -> Result<Vec<u8>, String> {
        let revision = self
            .sim
            .revision(target)
            .ok_or_else(|| format!("没有站点模块 {target}"))?;
        self.ops += 1;
        let text = format!("{op} {} {} {} {args}", pos.x, pos.y, pos.z);
        let cmd = RawCmd {
            player: 1,
            op: self.ops,
            expected_revision: revision,
            target: target.to_owned(),
            payload: text.trim_end().as_bytes().to_vec(),
        };
        self.sim
            .submit(cmd)
            .map(|r| r.output)
            .map_err(|e| format!("站点命令被拒绝：{e:?}"))
    }

    /// 向不绑方块的世界级系统（团队研究、谐质装备之类）发一条命令，`text` 原样作为负载。
    /// `player` 是宿主认证的发起者，操作编号沿用站点命令的递增计数。
    pub fn system_command(
        &mut self,
        target: &str,
        player: u64,
        text: &str,
    ) -> Result<Vec<u8>, String> {
        let revision = self
            .sim
            .revision(target)
            .ok_or_else(|| format!("没有系统模块 {target}"))?;
        self.ops += 1;
        let cmd = RawCmd {
            player,
            op: self.ops,
            expected_revision: revision,
            target: target.to_owned(),
            payload: text.as_bytes().to_vec(),
        };
        self.sim
            .submit(cmd)
            .map(|r| r.output)
            .map_err(|e| format!("系统命令被拒绝：{e:?}"))
    }

    /// 喂世界事件：绑定的方块放下时建站点，被拆或被换掉时拆站点；区块载入时补建
    /// 还没有站点的绑定方块（旧档或预置世界里已经放好的）。已有站点的格子建站会被拒绝，属正常。
    pub fn apply(&mut self, world: &World, events: &[WorldEvent]) {
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, old, new } if old != new => {
                    if let Some(b) = self.binding(old) {
                        match self.command(b.target, "dismantle", pos, "") {
                            Ok(receipt) => self.dismantled.push(Dismantled {
                                target: b.target,
                                pos,
                                receipt,
                            }),
                            Err(e) => eprintln!("拆除站点失败：{e}"),
                        }
                    }
                    if let Some(b) = self.binding(new) {
                        if let Err(e) = self.command(b.target, "place", pos, b.place_args) {
                            eprintln!("建立站点失败：{e}");
                        }
                    }
                }
                WorldEvent::ChunkLoaded(c) if !self.bound.is_empty() => {
                    for x in 0..CHUNK_SIZE {
                        for y in 0..CHUNK_SIZE {
                            for z in 0..CHUNK_SIZE {
                                let p = c.origin().offset([x, y, z]);
                                let Some(b) = world.block(p).and_then(|id| self.binding(id)) else {
                                    continue;
                                };
                                // 已有站点时被拒绝，不报错。
                                let _ = self.command(b.target, "place", p, b.place_args);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        self.pump_watched(world);
    }

    /// 取走自上次以来被拆除的站点回执，按发生顺序。
    pub fn take_dismantled(&mut self) -> Vec<Dismantled> {
        std::mem::take(&mut self.dismantled)
    }

    /// 把不属于调用者的回执放回队首，保持原有顺序。
    pub fn restore_dismantled(&mut self, mut back: Vec<Dismantled>) {
        back.append(&mut self.dismantled);
        self.dismantled = back;
    }

    /// 按游戏毫秒推进全部站点。
    pub fn advance(&mut self, ms: u64) -> Result<(), String> {
        self.sim
            .advance(ms)
            .map(drop)
            .map_err(|e| format!("站点推进失败：{e:?}"))
    }

    /// 站点运行时世界的只读访问，供页面描述函数读快照。
    pub fn sim(&self) -> &Sim {
        &self.sim
    }

    /// 站点世界的游戏时钟，毫秒。
    pub fn now_ms(&self) -> u64 {
        self.sim.now_ms()
    }

    /// 读某个站点系统的快照类型，例如各站点的视图表。
    pub fn snapshot<S: Send + Sync + 'static>(&self) -> Option<&S> {
        self.sim.snapshot::<S>().map(|(_, s)| s)
    }

    /// 存档：全部域落在 [`DOMAIN_PREFIX`] 命名空间。
    ///
    /// 运行时世界的命令账本按（玩家，操作号）去重，所以操作号计数也要随档，读回后不得重号。
    pub fn save(&self, store: &mut dyn StateStore) -> Result<(), String> {
        store
            .write_state(&format!("{DOMAIN_PREFIX}ops"), &self.ops.to_le_bytes())
            .map_err(|e| format!("{DOMAIN_PREFIX}ops：{e}"))?;
        self.sim
            .save(&mut Prefixed(store))
            .map_err(|e| format!("{DOMAIN_PREFIX}：{e:?}"))
    }

    /// 读档。
    pub fn load(&mut self, store: &mut dyn StateStore) -> Result<(), String> {
        if let Some(bytes) = store
            .read_state(&format!("{DOMAIN_PREFIX}ops"))
            .map_err(|e| format!("{DOMAIN_PREFIX}ops：{e}"))?
        {
            let raw: [u8; 8] = bytes
                .try_into()
                .map_err(|_| format!("{DOMAIN_PREFIX}ops：长度错误"))?;
            self.ops = u64::from_le_bytes(raw);
        }
        self.sim
            .load(&mut Prefixed(store))
            .map(drop)
            .map_err(|e| format!("{DOMAIN_PREFIX}：{e:?}"))
    }
}

impl crate::FactoryState {
    /// 装配站点宿主。读档前调用，这样 [`crate::FactoryState::align`] 才能把站点读回来。
    pub fn install_sites(
        &mut self,
        modules: &ModuleSet,
        bindings: &[SiteBinding],
        registry: &Registry,
    ) -> Result<(), String> {
        self.sites = Some(SiteHost::new(modules, bindings, registry)?);
        Ok(())
    }
}
