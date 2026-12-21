//! 存储网络的四种端口：转换口、供给口、导入口、导出口。
//!
//! 端口不存谐质，只有一个罐侧缓冲（总量 [`PORT_BUFFER`]），由宿主把相邻谐罐或管道接到
//! `fill`（灌入缓冲）与 `drain`（从缓冲取走）上。端口每个整秒对连着的终端结算一次：
//! - 转换口：`set mode in` 把缓冲整个吸进网络；`set mode out 谐质` 把该种自由谐质放进缓冲；
//! - 导入口：`set allow 谐质…` 白名单，`set keep 谐质 数量` 保留量，每秒至多 20 谐；
//! - 导出口：`set target 谐质 数量` 把缓冲补到目标量，每秒至多 20 谐；
//! - 供给口：`set batch 批次` 领取该批预留，每秒至多 20 谐，缓冲放不下就不领。

use crate::store_codec::{kind_key, parse_kind};
use crate::tuning::PORT_BUFFER;
use mw_magic::magic_essence_network_storage::{
    network_to_tank, tank_to_network, Amounts, Kind, Network, SupplyPort, SUPPLY_PER_S,
};
use mw_magic::magic_essence_network_storage_later::{ExportPort, ImportPort, PORT_PER_S};
use mw_runtime::{sites::parse, BlockPos};

/// 端口种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortKind {
    /// 转换口。
    Converter,
    /// 供给口。
    Supply,
    /// 导入口。
    Import,
    /// 导出口。
    Export,
}

impl PortKind {
    /// 放置参数里的名字，也是视图里的名字。
    pub fn key(self) -> &'static str {
        match self {
            Self::Converter => "converter",
            Self::Supply => "supply",
            Self::Import => "import",
            Self::Export => "export",
        }
    }
    pub(crate) fn from_key(s: &str) -> Option<Self> {
        [Self::Converter, Self::Supply, Self::Import, Self::Export]
            .into_iter()
            .find(|k| k.key() == s)
    }
}

/// 一个端口的全部状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Port {
    pub(crate) kind: PortKind,
    pub(crate) link: Option<BlockPos>,
    pub(crate) buf: Amounts,
    /// 转换口放出模式的谐质；`None` 表示吸入模式。
    pub(crate) out: Option<Kind>,
    pub(crate) allow: Vec<Kind>,
    pub(crate) keep: Amounts,
    pub(crate) target: Amounts,
    pub(crate) batch: Option<u32>,
}

fn total(a: &Amounts) -> u32 {
    a.values().sum()
}

impl Port {
    pub(crate) fn new(kind: PortKind) -> Self {
        Self {
            kind,
            link: None,
            buf: Amounts::new(),
            out: None,
            allow: Vec::new(),
            keep: Amounts::new(),
            target: Amounts::new(),
            batch: None,
        }
    }

    /// 拆除回执：缓冲里的谐质，宿主决定怎么还。
    pub(crate) fn receipt(&self) -> Vec<u8> {
        let list: Vec<String> = self
            .buf
            .iter()
            .map(|(k, n)| format!("{}={n}", kind_key(*k)))
            .collect();
        format!("buffer:{}", list.join(",")).into_bytes()
    }

    fn add(&mut self, k: Kind, n: u32) {
        if n > 0 {
            *self.buf.entry(k).or_insert(0) += n;
        }
    }

    fn sub(&mut self, k: Kind, n: u32) {
        if let Some(v) = self.buf.get_mut(&k) {
            *v -= n;
            if *v == 0 {
                self.buf.remove(&k);
            }
        }
    }

    /// 端口自己的操作：设置、灌入、取走。
    pub(crate) fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("fill", [k, n]) => {
                let (k, n): (Kind, u32) = (parse_kind(k)?, parse(n)?);
                let room = PORT_BUFFER - total(&self.buf);
                let got = n.min(room);
                self.add(k, got);
                Ok(got.to_le_bytes().to_vec())
            }
            ("drain", [k, n]) => {
                let k = parse_kind(k)?;
                let got = parse::<u32>(n)?.min(self.buf.get(&k).copied().unwrap_or(0));
                self.sub(k, got);
                Ok(got.to_le_bytes().to_vec())
            }
            ("set", rest) => {
                self.set(rest)?;
                Ok(Vec::new())
            }
            _ => Err("不认识的操作或参数".into()),
        }
    }

    fn set(&mut self, args: &[&str]) -> Result<(), String> {
        let k = self.kind;
        match (args, k) {
            (["mode", "in"], PortKind::Converter) => self.out = None,
            (["mode", "out", e], PortKind::Converter) => self.out = Some(parse_kind(e)?),
            (["allow", list @ ..], PortKind::Import) => {
                let mut v = Vec::new();
                for s in list {
                    let e = parse_kind(s)?;
                    if !v.contains(&e) {
                        v.push(e);
                    }
                }
                self.allow = v;
            }
            (["keep", e, n], PortKind::Import) => {
                self.keep.insert(parse_kind(e)?, parse(n)?);
            }
            (["target", e, n], PortKind::Export) => {
                self.target.insert(parse_kind(e)?, parse(n)?);
            }
            (["batch", "none"], PortKind::Supply) => self.batch = None,
            (["batch", b], PortKind::Supply) => self.batch = Some(parse(b)?),
            _ => return Err("这个端口没有这项设置".into()),
        }
        Ok(())
    }

    /// 对终端的网络结算一个整秒。返回是否有谐质移动。
    pub(crate) fn step(&mut self, net: &mut Network) -> bool {
        match self.kind {
            PortKind::Converter => self.convert(net),
            PortKind::Import => self.import(net),
            PortKind::Export => self.export(net),
            PortKind::Supply => self.supply(net),
        }
    }

    fn convert(&mut self, net: &mut Network) -> bool {
        let mut moved = 0;
        match self.out {
            None => {
                let kinds: Vec<Kind> = self.buf.keys().copied().collect();
                for k in kinds {
                    let mut tank = self.buf[&k];
                    moved += tank_to_network(net, k, &mut tank);
                    self.buf.insert(k, tank);
                }
                self.buf.retain(|_, n| *n > 0);
            }
            Some(k) => {
                let got = network_to_tank(net, k, PORT_BUFFER - total(&self.buf));
                self.add(k, got);
                moved = got;
            }
        }
        moved > 0
    }

    fn import(&mut self, net: &mut Network) -> bool {
        let mut left = PORT_PER_S;
        let mut any = false;
        for k in self.allow.clone() {
            let keep = self.keep.get(&k).copied().unwrap_or(0);
            let mut tank = self.buf.get(&k).copied().unwrap_or(0);
            let before = tank;
            // 把可抽量限在本秒剩余额度内，多种谐质共用每秒 20 谐。
            let shown = tank.min(keep.saturating_add(left));
            let mut port = ImportPort::new(&[k]);
            port.set_keep(k, keep);
            let mut view = shown;
            let m = port.step(net, k, &mut view, 1000);
            tank = before - m;
            left -= m;
            any |= m > 0;
            self.buf.insert(k, tank);
        }
        self.buf.retain(|_, n| *n > 0);
        any
    }

    fn export(&mut self, net: &mut Network) -> bool {
        let mut left = PORT_PER_S;
        let mut any = false;
        for (k, goal) in self.target.clone() {
            let have = self.buf.get(&k).copied().unwrap_or(0);
            let others = total(&self.buf) - have;
            let goal = goal.min(have.saturating_add(left));
            let mut tank = have;
            let m = ExportPort::default().step(net, k, &mut tank, goal, PORT_BUFFER - others, 1000);
            left -= m;
            any |= m > 0;
            if m > 0 {
                self.add(k, m);
            }
        }
        any
    }

    fn supply(&mut self, net: &mut Network) -> bool {
        let Some(batch) = self.batch else {
            return false;
        };
        // 一次最多领 SUPPLY_PER_S，缓冲放不下就这秒不领，预留保持原样。
        if PORT_BUFFER - total(&self.buf) < SUPPLY_PER_S {
            return false;
        }
        let got = SupplyPort::default().claim(net, batch, 1000);
        let any = !got.is_empty();
        for (k, n) in got {
            self.add(k, n);
        }
        any
    }
}
