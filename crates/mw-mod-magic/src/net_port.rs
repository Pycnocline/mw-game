//! 存储网络的四种端口：转换口、供给口、导入口、导出口。
//!
//! 端口接上贴着的谐罐（`set tank x y z`）后直接对罐结算；没接罐时对自己的缓冲
//! （总量 [`PORT_BUFFER`]，`fill` 灌入、`drain` 取走）。端口每个整秒对连着的终端结算一次：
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

pub(crate) fn receipt(a: &Amounts) -> Vec<u8> {
    let list: Vec<String> = a
        .iter()
        .map(|(k, n)| format!("{}={n}", kind_key(*k)))
        .collect();
    format!("buffer:{}", list.join(",")).into_bytes()
}

/// 一个端口的全部状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Port {
    pub(crate) kind: PortKind,
    pub(crate) link: Option<BlockPos>,
    pub(crate) buf: Amounts,
    /// 贴着的谐罐（供给口则可贴工作台）；接上后直接对它结算，不经缓冲。
    pub(crate) tank: Option<BlockPos>,
    /// 转换口放出模式的谐质；`None` 表示吸入模式。
    pub(crate) out: Option<Kind>,
    pub(crate) allow: Vec<Kind>,
    pub(crate) keep: Amounts,
    pub(crate) target: Amounts,
    pub(crate) batch: Option<u32>,
}

pub(crate) fn total(a: &Amounts) -> u32 {
    a.values().sum()
}

pub(crate) fn add(a: &mut Amounts, k: Kind, n: u32) {
    if n > 0 {
        *a.entry(k).or_insert(0) += n;
    }
}

pub(crate) fn sub(a: &mut Amounts, k: Kind, n: u32) {
    if let Some(v) = a.get_mut(&k) {
        *v -= n;
        if *v == 0 {
            a.remove(&k);
        }
    }
}

/// 端口本秒对接的一侧：自己的缓冲，或贴着的谐罐。
pub(crate) struct Side<'a> {
    /// 接在工作台上时用工作台的批次；`None` 表示用端口自己的。
    pub(crate) batch: Option<Option<u32>>,
    pub(crate) held: &'a mut Amounts,
    pub(crate) cap: u32,
    /// 谐罐只装一种谐质。
    pub(crate) single: bool,
}

impl Side<'_> {
    fn takes(&self, k: Kind) -> bool {
        !self.single || self.held.keys().all(|h| *h == k)
    }
}

impl Port {
    pub(crate) fn new(kind: PortKind) -> Self {
        Self {
            kind,
            link: None,
            buf: Amounts::new(),
            tank: None,
            out: None,
            allow: Vec::new(),
            keep: Amounts::new(),
            target: Amounts::new(),
            batch: None,
        }
    }

    /// 拆除回执：缓冲里的谐质，宿主决定怎么还。
    pub(crate) fn receipt(&self) -> Vec<u8> {
        receipt(&self.buf)
    }

    /// 端口自己的操作：设置、灌入、取走。
    pub(crate) fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("fill", [k, n]) => {
                let (k, n): (Kind, u32) = (parse_kind(k)?, parse(n)?);
                let got = n.min(PORT_BUFFER - total(&self.buf));
                add(&mut self.buf, k, got);
                Ok(got.to_le_bytes().to_vec())
            }
            ("drain", [k, n]) => {
                let k = parse_kind(k)?;
                let got = parse::<u32>(n)?.min(self.buf.get(&k).copied().unwrap_or(0));
                sub(&mut self.buf, k, got);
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

    /// 对终端的网络结算一个整秒。`side` 是端口接的谐罐，没接罐时用自己的缓冲。
    /// 返回是否有谐质移动。
    pub(crate) fn step(&mut self, net: &mut Network, side: Option<Side<'_>>) -> bool {
        let mut buf = std::mem::take(&mut self.buf);
        let mut side = side.unwrap_or(Side {
            held: &mut buf,
            cap: PORT_BUFFER,
            single: false,
            batch: None,
        });
        let moved = match self.kind {
            PortKind::Converter => self.convert(net, &mut side),
            PortKind::Import => self.import(net, &mut side),
            PortKind::Export => self.export(net, &mut side),
            PortKind::Supply => self.supply(net, &mut side),
        };
        self.buf = buf;
        moved
    }

    fn convert(&self, net: &mut Network, side: &mut Side<'_>) -> bool {
        let mut moved = 0;
        match self.out {
            None => {
                let kinds: Vec<Kind> = side.held.keys().copied().collect();
                for k in kinds {
                    let mut tank = side.held[&k];
                    moved += tank_to_network(net, k, &mut tank);
                    side.held.insert(k, tank);
                }
                side.held.retain(|_, n| *n > 0);
            }
            Some(k) if side.takes(k) => {
                moved = network_to_tank(net, k, side.cap - total(side.held));
                add(side.held, k, moved);
            }
            Some(_) => {}
        }
        moved > 0
    }

    fn import(&self, net: &mut Network, side: &mut Side<'_>) -> bool {
        let mut left = PORT_PER_S;
        for &k in &self.allow {
            let keep = self.keep.get(&k).copied().unwrap_or(0);
            let before = side.held.get(&k).copied().unwrap_or(0);
            // 把可抽量限在本秒剩余额度内，多种谐质共用每秒 20 谐。
            let mut view = before.min(keep.saturating_add(left));
            let mut port = ImportPort::new(&[k]);
            port.set_keep(k, keep);
            let m = port.step(net, k, &mut view, 1000);
            left -= m;
            sub(side.held, k, m);
        }
        left < PORT_PER_S
    }

    fn export(&self, net: &mut Network, side: &mut Side<'_>) -> bool {
        let mut left = PORT_PER_S;
        for (&k, &goal) in &self.target {
            if !side.takes(k) {
                continue;
            }
            let have = side.held.get(&k).copied().unwrap_or(0);
            let others = total(side.held) - have;
            let goal = goal.min(have.saturating_add(left));
            let mut tank = have;
            let m = ExportPort::default().step(net, k, &mut tank, goal, side.cap - others, 1000);
            left -= m;
            add(side.held, k, m);
        }
        left < PORT_PER_S
    }

    fn supply(&self, net: &mut Network, side: &mut Side<'_>) -> bool {
        let Some(batch) = side.batch.unwrap_or(self.batch) else {
            return false;
        };
        // 一次最多领 SUPPLY_PER_S，缓冲放不下就这秒不领，预留保持原样。
        if side.cap - total(side.held) < SUPPLY_PER_S {
            return false;
        }
        let got = SupplyPort::default().claim(net, batch, 1000);
        let any = !got.is_empty();
        for (k, n) in got {
            add(side.held, k, n);
        }
        any
    }
}
