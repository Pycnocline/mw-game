//! 通道分配：线缆只管连通，容量由控制核提供，没有控制核的小网有一个固定上限。
//!
//! 一张网是一组相连的线缆与控制核。网里的控制核无论是否相邻，容量都合并计算，
//! 核数不设上限。容量不够时离控制核近的设备先接入，同距离按设备编号升序。

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use crate::routing::{distances, neighbors};
use crate::{Cell, DeviceId};

/// 一张网能接多少台占通道设备。容量算法只经过这个接口，换一种算法不用动分配和连通。
pub trait Capacity {
    /// `cores` 是这张网里控制核的块数，零表示没有控制核的小网。
    fn total(&self, cores: u32) -> u32;
}

/// 容量数值，默认值读自 `data/vault_channels.json`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    /// 每块控制核提供的通道数。
    pub per_core: u32,
    /// 没有控制核的小网最多接入的占通道设备数。
    pub small_net: u32,
}

impl Default for Rules {
    fn default() -> Self {
        static RULES: OnceLock<Rules> = OnceLock::new();
        *RULES.get_or_init(|| {
            Rules::parse(include_str!("../data/vault_channels.json")).expect("内置通道数值合法")
        })
    }
}

impl Capacity for Rules {
    fn total(&self, cores: u32) -> u32 {
        match cores {
            0 => self.small_net,
            n => self.per_core.saturating_mul(n),
        }
    }
}

impl Rules {
    /// 解析数据文件。两个字段都必填。
    pub fn parse(text: &str) -> Result<Self, String> {
        let value: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let field = |name: &str| {
            value
                .get(name)
                .and_then(serde_json::Value::as_u64)
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(|| format!("通道数值缺少 {name}"))
        };
        Ok(Self {
            per_core: field("per_core")?,
            small_net: field("small_net")?,
        })
    }
}

/// 线缆外观。两种线缆在通道上没有区别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Light,
    Trunk,
}

/// 染色线缆的颜色，方块名后缀。颜色编号是下标加一，0 表示没染色。
pub const LINE_COLORS: [&str; 6] = ["red", "orange", "yellow", "green", "cyan", "blue"];

/// 把线缆方块名（可带 `base:`）拆成没染色的本名和颜色编号。不是线缆返回 `None`。
pub fn line_color(name: &str) -> Option<(&str, u8)> {
    let dyed = LINE_COLORS.iter().zip(1u8..).find_map(|(c, i)| {
        let base = name.strip_suffix(c)?.strip_suffix('_')?;
        Some((base, i))
    });
    let (base, color) = dyed.unwrap_or((name, 0));
    let short = base.strip_prefix("base:").unwrap_or(base);
    matches!(short, "vault_line_light" | "vault_line_trunk").then_some((base, color))
}

/// 占 1 条通道的设备种类：终端、驱动器、外部存储接口、供料口、隔离口。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceKind {
    Terminal,
    Rack,
    ExtPort,
    Feed,
    Gate,
    /// 单品巨库的控制器。
    BulkItem,
    /// 单液巨库的控制器。
    BulkFluid,
    /// 库存信号口。
    Signal,
}

/// 线缆、控制核和占通道设备的摆放。线缆与控制核导电，设备是挂在导电格旁的叶子。
#[derive(Clone, Debug, Default)]
pub struct Layout {
    pub lines: BTreeMap<Cell, LineKind>,
    pub cores: BTreeSet<Cell>,
    pub devices: BTreeMap<DeviceId, (DeviceKind, Cell)>,
    /// 扳手断开的面：第 i 位依次为 +x、-x、+y、-y、+z、-z。任一侧断开就不通。
    pub cuts: BTreeMap<Cell, u8>,
    /// 染过色的线缆及颜色编号。两格颜色不同就不通；没染色的和什么都通。
    pub colors: BTreeMap<Cell, u8>,
    pub rules: Rules,
}

/// 每台设备的结果，可直接显示给玩家。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// 在线，附到最近控制核（小网则到起点设备）经过的导电格数。
    Online { hops: u32 },
    /// 全网的通道总量用完。
    NoChannel,
    /// 小网设备超过上限，需要控制核。
    NeedsController,
    /// 没有挨着任何线缆或控制核。
    Unreachable,
}

impl Verdict {
    pub fn online(&self) -> bool {
        matches!(self, Verdict::Online { .. })
    }
}

/// 一张网的通道账。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NetUsage {
    /// 已接入的设备数。
    pub used: u32,
    /// 通道总量。
    pub total: u32,
    /// 挂在这张网上但没接上的设备，编号升序。
    pub offline: Vec<DeviceId>,
}

/// 一次分配的全部结果。
#[derive(Clone, Debug, Default)]
pub struct Allocation {
    pub verdicts: BTreeMap<DeviceId, Verdict>,
    /// 每个导电格所属网络的序号。
    pub labels: BTreeMap<Cell, usize>,
    /// 按网络序号排列。
    pub nets: Vec<NetUsage>,
}

impl Layout {
    /// `at` 周围接得通的格子。
    pub fn around(&self, at: Cell) -> impl Iterator<Item = Cell> + '_ {
        let cut = |c: &Cell| self.cuts.get(c).copied().unwrap_or(0);
        let own = cut(&at);
        let color = self.colors.get(&at).copied();
        // `neighbors` 的第 i 个方向对应断面位 `i ^ 1`，对面那一侧对应位 `i`。
        neighbors(at)
            .into_iter()
            .enumerate()
            .filter(move |(i, n)| own & (1 << (i ^ 1)) == 0 && cut(n) & (1 << i) == 0)
            .filter(move |(_, n)| match (color, self.colors.get(n)) {
                (Some(a), Some(&b)) => a == b,
                _ => true,
            })
            .map(|(_, n)| n)
    }

    fn conducts(&self, c: &Cell) -> bool {
        self.lines.contains_key(c) || self.cores.contains(c)
    }

    /// 导电格的连通块，以及每格所属块的序号。
    fn components(&self) -> (Vec<BTreeSet<Cell>>, BTreeMap<Cell, usize>) {
        let mut label: BTreeMap<Cell, usize> = BTreeMap::new();
        let mut out = Vec::new();
        for &start in self.lines.keys().chain(self.cores.iter()) {
            if label.contains_key(&start) {
                continue;
            }
            label.insert(start, out.len());
            let mut comp = BTreeSet::from([start]);
            let mut stack = vec![start];
            while let Some(c) = stack.pop() {
                for n in self.around(c) {
                    if self.conducts(&n) && comp.insert(n) {
                        label.insert(n, out.len());
                        stack.push(n);
                    }
                }
            }
            out.push(comp);
        }
        (out, label)
    }

    /// 给每台设备算出结果。互不相连的网络分别计算。
    pub fn allocate(&self) -> BTreeMap<DeviceId, Verdict> {
        self.allocate_nets().verdicts
    }

    /// 同 [`Layout::allocate`]，另给出网络划分和每张网的通道账。
    pub fn allocate_nets(&self) -> Allocation {
        self.allocate_with(&self.rules)
    }

    /// 用给定的容量算法分配。
    pub fn allocate_with(&self, capacity: &dyn Capacity) -> Allocation {
        let mut verdicts = BTreeMap::new();
        let (comps, labels) = self.components();
        // 设备夹在几张网之间时归先发现的那张。
        let owner = |at: Cell| {
            self.around(at)
                .filter_map(|n| labels.get(&n).copied())
                .min()
        };
        let mut members: Vec<Vec<DeviceId>> = vec![Vec::new(); comps.len()];
        for (&id, &(_, at)) in &self.devices {
            match owner(at) {
                Some(i) => members[i].push(id),
                None => {
                    verdicts.insert(id, Verdict::Unreachable);
                }
            }
        }
        let nets = comps
            .iter()
            .zip(members)
            .map(|(comp, ids)| self.allocate_net(capacity, comp, &ids, &mut verdicts))
            .collect();
        Allocation {
            verdicts,
            labels,
            nets,
        }
    }

    /// `ids` 按编号升序。
    fn allocate_net(
        &self,
        capacity: &dyn Capacity,
        comp: &BTreeSet<Cell>,
        ids: &[DeviceId],
        out: &mut BTreeMap<DeviceId, Verdict>,
    ) -> NetUsage {
        let cores: BTreeSet<Cell> = comp
            .iter()
            .filter(|c| self.cores.contains(*c))
            .copied()
            .collect();
        let small = cores.is_empty();
        let total = capacity.total(u32::try_from(cores.len()).unwrap_or(u32::MAX));
        let (sources, full) = if small {
            // 小网以编号最小的设备为起点。
            let start = ids.first().map_or_else(BTreeSet::new, |id| {
                self.around(self.devices[id].1)
                    .filter(|n| comp.contains(n))
                    .collect()
            });
            (start, Verdict::NeedsController)
        } else {
            (cores, Verdict::NoChannel)
        };
        let dist = distances(comp, &sources, |c| self.around(c));
        // 夹在两张网之间的小网起点可能连不上本网的某些格，按不可达处理。
        let mut order: Vec<(u32, DeviceId)> = ids
            .iter()
            .filter_map(|&id| {
                let near = self
                    .around(self.devices[&id].1)
                    .filter_map(|n| dist.get(&n).copied())
                    .min();
                if near.is_none() {
                    out.insert(id, Verdict::Unreachable);
                }
                near.map(|d| (d + 1, id))
            })
            .collect();
        if !small {
            order.sort_unstable();
        }
        let mut usage = NetUsage {
            total,
            ..NetUsage::default()
        };
        for (hops, id) in order {
            if usage.used < total {
                usage.used += 1;
                out.insert(id, Verdict::Online { hops });
            } else {
                usage.offline.push(id);
                out.insert(id, full.clone());
            }
        }
        usage.offline.sort_unstable();
        usage
    }
}
