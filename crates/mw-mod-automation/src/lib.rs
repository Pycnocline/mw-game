//! 库存预警和路线查询。place x y z 基地号 所有者，watch 物品 阈值，stock 物品 实存，
//! pause 或 resume 挂起或恢复。node 相对坐标 服务毫秒 余量，cut 相对坐标，
//! route 起点三坐标 终点三坐标 包量，clear 解除路线要求。所有操作名后须带站点坐标。
//! 只执行本站通知。不会以客户端提供的身份下单或改变别处机器。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]
mod lanes;
mod live;
pub use lanes::{Lane, Lanes};
pub use live::Binding;
mod network;
mod watch;
use mw_runtime::{
    sites::{next_second, parse, MakeSampler, Site, SiteViews, Sites},
    BuildError, Builder, Module, Reader, Writer,
};
use network::Network;
pub use network::Route;
use std::{collections::BTreeMap, num::NonZeroU64};
pub use watch::Alert;
use watch::Watch;

/// 模块与存档域。
pub const AUTOMATION_ID: &str = "base:automation";
/// 登记库存规则与寻路系统。
pub struct AutomationModule;
/// 从装配入口注入数据的调度台模块。只接收物流的只读投影。
/// 参数为每个系统实例造一个读取函数，函数可自带一张共用的 [`Lanes`]。
pub struct Connected(pub MakeSampler<Desk>);
impl Module for AutomationModule {
    fn id(&self) -> &'static str {
        AUTOMATION_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        Connected(|| Box::new(|_, _| false)).build(b)
    }
}
impl Module for Connected {
    fn id(&self) -> &'static str {
        AUTOMATION_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let r = b.registry();
        r.kind("block");
        r.ids(
            "block",
            ["base:route_node", "base:route_desk_block"].map(str::to_owned),
        )?;
        b.system(Sites::<Desk>::new(b.seed()).observing(&["base:logistics"], self.0))
    }
}
/// 按世界位置查询的调度台。
pub type AutomationSnapshot = SiteViews<Reading>;

/// 调度台状态。发生故障时保留当前路线约束，修复后自动恢复。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    /// 基地号。
    pub base: u32,
    /// 通知接收者。
    pub owner: u64,
    /// 是否由所有者手动暂停。
    pub paused: bool,
    /// 规则及其上次执行成果，按物品标识索引。
    pub alerts: BTreeMap<String, Alert>,
    /// 当前管线是否可运送所需包量及预计时长。
    pub route: Route,
}

/// 库存规则的唯一所有者，按秒查询当前的物流凭证。
#[derive(Clone)]
pub struct Desk {
    live: Option<Binding>,
    base: u32,
    owner: u64,
    paused: bool,
    rules: BTreeMap<String, Watch>,
    graph: Network,
    route: Route,
}
impl Desk {
    fn active(&self) -> bool {
        !self.paused && matches!(self.route, Route::None | Route::Ready { .. })
    }
}

impl Site for Desk {
    const ID: &'static str = AUTOMATION_ID;
    type View = Reading;
    fn place(args: &[&str]) -> Result<Self, String> {
        let [base, owner] = args else {
            return Err("请提供基地号和所有者".into());
        };
        Ok(Self {
            live: None,
            base: parse(base)?,
            owner: parse(owner)?,
            paused: false,
            rules: BTreeMap::new(),
            graph: Network::default(),
            route: Route::None,
        })
    }
    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("bind", [key, id, x, y, z, a, b, c, packet]) => {
                if !self.rules.contains_key(*key) || self.rules.len() != 1 {
                    return Err("实时绑定需有一条同名库存规则".into());
                }
                self.live = Some(Binding::new(
                    key,
                    parse(id)?,
                    [parse(x)?, parse(y)?, parse(z)?],
                    [parse(a)?, parse(b)?, parse(c)?],
                    parse(packet)?,
                )?);
                self.route = Route::Unreachable;
                self.rules.get_mut(*key).unwrap().alert.stock = None;
            }
            ("pause" | "resume", []) => self.paused = op == "pause",
            _ if self.live.is_some() => return Err("已绑定真实物流，不能手工改写".into()),
            ("watch", [item, n]) => {
                if item.len() > 128
                    || self.rules.contains_key(*item)
                    || self.rules.len() >= mw_steward::MAX_RULES_PER_BASE
                {
                    return Err("物品已登记或规则超限".into());
                }
                let rule = Watch::new(
                    self.rules.len() as u32,
                    self.base,
                    self.owner,
                    item,
                    parse(n)?,
                )?;
                self.rules.insert((*item).to_owned(), rule);
            }
            ("stock", [item, n]) => self.rules.get_mut(*item).ok_or("尚未登记该物品")?.observe(
                self.base,
                item,
                parse(n)?,
            ),
            _ => {
                self.graph.edit(op, args)?;
                self.route = self.graph.query();
            }
        }
        Ok(Vec::new())
    }
    fn delay_ms(&self, now: u64) -> Option<NonZeroU64> {
        if self.live.is_some() && !self.paused {
            return next_second(now);
        }
        if !self.active() {
            return None;
        }
        let next = next_second(now)?.get();
        self.rules
            .values()
            .filter_map(|r| r.delay(now, next))
            .min()
            .and_then(NonZeroU64::new)
    }
    fn advance(&mut self, _: u64, to: u64, _: u64) -> bool {
        if to % 1000 != 0 || !self.active() {
            return false;
        }
        let mut changed = false;
        for r in self.rules.values_mut() {
            changed |= r.evaluate(self.base, self.owner, to);
        }
        changed
    }
    fn view(&self) -> Reading {
        Reading {
            base: self.base,
            owner: self.owner,
            paused: self.paused,
            alerts: self
                .rules
                .iter()
                .map(|(item, r)| (item.clone(), r.alert.clone()))
                .collect(),
            route: self.route.clone(),
        }
    }
    fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u32(self.base)
            .u64(self.owner)
            .u8(self.paused as u8)
            .u32(self.rules.len() as u32);
        for (item, rule) in &self.rules {
            w.str(item);
            rule.write(&mut w);
        }
        self.graph.write(&mut w);
        if let Some(input) = &self.live {
            input.write(&mut w, &self.route);
        }
        w.finish()
    }
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        let (base, owner, paused, count) = (r.u32()?, r.u64()?, r.u8()?, r.u32()? as usize);
        if paused > 1 || count > mw_steward::MAX_RULES_PER_BASE {
            return Err("规则数量或状态错误".into());
        }
        let mut rules = BTreeMap::new();
        for _ in 0..count {
            let item = r.str()?;
            if item.is_empty()
                || item.len() > 128
                || rules
                    .insert(item.to_owned(), Watch::read(&mut r)?)
                    .is_some()
            {
                return Err("非法或重复的规则".into());
            }
        }
        let graph = Network::read(&mut r)?;
        let (live, route) = if r.is_empty() {
            (None, graph.query())
        } else {
            let (binding, route) = Binding::read(&mut r)?;
            if rules.len() != 1 || !rules.contains_key(&binding.key) {
                return Err("实时库存绑定丢失".into());
            }
            (Some(binding), route)
        };
        if !r.is_empty() {
            return Err("自动化存档未读完".into());
        }
        Ok(Self {
            live,
            base,
            owner,
            paused: paused != 0,
            rules,
            graph,
            route,
        })
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "automation",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["automation"],
    domains: &[AUTOMATION_ID],
};
