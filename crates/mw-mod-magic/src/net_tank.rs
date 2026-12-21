//! 谐罐：只装一种谐质的方块容器。容量取 `mw-magic` 的规则值。
//! 操作只有 `fill 谐质 数量` 与 `drain 谐质 数量`，输出实际量（4 字节小端）。

use crate::net_port::{add, sub, total};
use crate::store_codec::parse_kind;
use mw_magic::magic_automation_arms::DENSE_TANK_CAP;
use mw_magic::magic_essence_network_storage::Amounts;
use mw_magic::magic_infusion_interface::{TANK_CAP_NORMAL, TANK_CAP_REINFORCED};
use mw_runtime::sites::parse;

/// 谐罐档位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TankKind {
    /// 普通谐罐。
    Normal,
    /// 加固谐罐。
    Reinforced,
    /// 高密度谐罐。
    Dense,
}

impl TankKind {
    /// 全部档位。
    pub const ALL: [Self; 3] = [Self::Normal, Self::Reinforced, Self::Dense];

    /// 放置参数里的名字。
    pub fn key(self) -> &'static str {
        match self {
            Self::Normal => "tank",
            Self::Reinforced => "tank_reinforced",
            Self::Dense => "tank_dense",
        }
    }

    /// 容量（谐）。
    pub fn capacity(self) -> u32 {
        match self {
            Self::Normal => TANK_CAP_NORMAL,
            Self::Reinforced => TANK_CAP_REINFORCED,
            Self::Dense => DENSE_TANK_CAP,
        }
    }
}

/// 一个谐罐。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tank {
    pub(crate) kind: TankKind,
    /// 至多一种谐质。
    pub(crate) held: Amounts,
}

impl Tank {
    pub(crate) fn new(kind: TankKind) -> Self {
        Self {
            kind,
            held: Amounts::new(),
        }
    }

    pub(crate) fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        let [k, n] = args else {
            return Err("需要谐质与数量".into());
        };
        let (k, n) = (parse_kind(k)?, parse::<u32>(n)?);
        let got = match op {
            "fill" => {
                if self.held.keys().any(|h| *h != k) {
                    return Err("谐罐里是另一种谐质".into());
                }
                let got = n.min(self.kind.capacity() - total(&self.held));
                add(&mut self.held, k, got);
                got
            }
            "drain" => {
                let got = n.min(self.held.get(&k).copied().unwrap_or(0));
                sub(&mut self.held, k, got);
                got
            }
            _ => return Err("谐罐只有 fill 与 drain".into()),
        };
        Ok(got.to_le_bytes().to_vec())
    }
}
