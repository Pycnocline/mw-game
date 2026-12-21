//! 谐质存储终端站点：一个终端方块一张存储网络（元件加预留），随方块独立存档。
//!
//! 规则全在 `mw-magic::magic_essence_network_storage`，这里只做宿主：命令解析、视图与存档。
//! 站点命令（宿主发 `<操作> x y z <参数>`）：
//! - `place [档位]`：放下时带一个 1 至 3 级元件，默认 1 级；
//! - `cell 档位`：再装一个元件，最多 [`MAX_CELLS`] 个；
//! - `insert 谐质 数量`、`withdraw 谐质 数量`：存取，输出实际量（4 字节小端）；
//! - `order 批次 谐质 数量 …`：整批预留，缺口不空则整单失败，错误里带缺口。
//!
//! 谐质名取 [`mw_magic::Essence::key`]，游离谐写 `free`。站点不随时间变化，永不唤醒。
//! 拆除时回执 `stock:谐质=数量,…`，由宿主决定怎么还给玩家，库存不会凭空消失。

use crate::store_codec::{decode_net, encode_net, kind_key, parse_kind};
use crate::tuning::MAX_CELLS;
use mw_magic::magic_essence_network_storage::{Amounts, Cell, CellTier, Kind, Network};
use mw_magic::Essence;
use mw_runtime::sites::{parse, Site};
use std::collections::BTreeMap;
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const STORE_ID: &str = "base:essence_store";

/// 终端的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreView {
    /// 各种谐质的总存量（含预留）。
    pub stock: BTreeMap<Kind, u32>,
    /// 各种谐质的已预留量。
    pub reserved: BTreeMap<Kind, u32>,
    /// 元件数。
    pub cells: usize,
    /// 全部元件的总容量。
    pub capacity: u32,
}

/// 一座谐质存储终端。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EssenceStore {
    net: Network,
}

pub(crate) fn tier(s: &str) -> Result<CellTier, String> {
    match s {
        "1" => Ok(CellTier::T1),
        "2" => Ok(CellTier::T2),
        "3" => Ok(CellTier::T3),
        _ => Err("元件档位应为 1、2 或 3".into()),
    }
}

fn all_kinds() -> impl Iterator<Item = Kind> {
    Essence::ALL.into_iter().map(Kind::Ess).chain([Kind::Free])
}

impl EssenceStore {
    pub(crate) fn from_net(net: Network) -> Self {
        Self { net }
    }

    pub(crate) fn net_mut(&mut self) -> &mut Network {
        &mut self.net
    }
}

impl Site for EssenceStore {
    const ID: &'static str = STORE_ID;
    type View = StoreView;

    fn place(args: &[&str]) -> Result<Self, String> {
        let t = match args {
            [] => CellTier::T1,
            [t] => tier(t)?,
            _ => return Err("放置参数应为 [档位]".into()),
        };
        Ok(Self {
            net: Network::new(vec![Cell::new(t)]),
        })
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("cell", [t]) => {
                let t = tier(t)?;
                if self.net.cells().len() >= MAX_CELLS {
                    return Err(format!("元件已满（最多 {MAX_CELLS} 个）"));
                }
                let mut cells = self.net.cells().to_vec();
                cells.push(Cell::new(t));
                let reserved = self.net.reservations().clone();
                self.net = Network::restore(cells, reserved).ok_or("预留与存量不符")?;
                Ok(Vec::new())
            }
            ("insert", [k, n]) => {
                let n = self.net.insert(parse_kind(k)?, parse(n)?);
                Ok(n.to_le_bytes().to_vec())
            }
            ("withdraw", [k, n]) => {
                let n = self.net.withdraw(parse_kind(k)?, parse(n)?);
                Ok(n.to_le_bytes().to_vec())
            }
            ("order", [batch, rest @ ..]) if !rest.is_empty() && rest.len() % 2 == 0 => {
                let mut need = Amounts::new();
                for p in rest.chunks_exact(2) {
                    let (k, n): (Kind, u32) = (parse_kind(p[0])?, parse(p[1])?);
                    if n == 0 || need.insert(k, n).is_some() {
                        return Err("数量为零或谐质重复".into());
                    }
                }
                self.net.order(parse(batch)?, &need).map_err(|miss| {
                    if miss.is_empty() {
                        "批次号已存在".to_owned()
                    } else {
                        let list: Vec<String> = miss
                            .iter()
                            .map(|(k, n)| format!("{}={n}", kind_key(*k)))
                            .collect();
                        format!("缺口：{}", list.join(","))
                    }
                })?;
                Ok(Vec::new())
            }
            _ => Err("不认识的操作或参数".into()),
        }
    }

    fn dismantle(&mut self, _: Option<u64>) -> Result<Vec<u8>, String> {
        let list: Vec<String> = all_kinds()
            .filter(|k| self.net.stock(*k) > 0)
            .map(|k| format!("{}={}", kind_key(k), self.net.stock(k)))
            .collect();
        Ok(format!("stock:{}", list.join(",")).into_bytes())
    }

    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        None
    }

    fn advance(&mut self, _: u64, _: u64, _: u64) -> bool {
        false
    }

    fn view(&self) -> StoreView {
        let by = |f: &dyn Fn(Kind) -> u32| -> BTreeMap<Kind, u32> {
            all_kinds()
                .map(|k| (k, f(k)))
                .filter(|(_, n)| *n > 0)
                .collect()
        };
        StoreView {
            stock: by(&|k| self.net.stock(k)),
            reserved: by(&|k| self.net.reserved(k)),
            cells: self.net.cells().len(),
            capacity: self.net.cells().iter().map(|c| c.tier().capacity()).sum(),
        }
    }

    fn encode(&self) -> Vec<u8> {
        encode_net(&self.net)
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        decode_net(bytes).map(Self::from_net)
    }
}
