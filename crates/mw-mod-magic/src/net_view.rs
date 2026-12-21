//! 谐质存储网络的只读视图。

use crate::net::EssenceNet;
use crate::net_pipe::Dir;
use crate::net_port::PortKind;
use crate::net_tank::TankKind;
use crate::store::StoreView;
use mw_magic::magic_essence_network_storage::Kind;
use mw_runtime::sites::Site;
use mw_runtime::BlockPos;
use std::collections::BTreeMap;

/// 端口的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortView {
    /// 种类。
    pub kind: PortKind,
    /// 连着的终端。
    pub link: Option<BlockPos>,
    /// 罐侧缓冲里的谐质。
    pub buffer: BTreeMap<Kind, u32>,
}

/// 整个系统的只读视图。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NetView {
    /// 各终端。
    pub terminals: BTreeMap<BlockPos, StoreView>,
    /// 各端口。
    pub ports: BTreeMap<BlockPos, PortView>,
    /// 各谐罐。
    pub tanks: BTreeMap<BlockPos, TankView>,
    /// 各管段的过滤白名单。
    pub pipes: BTreeMap<BlockPos, Vec<Kind>>,
    /// 各泵的朝向。
    pub pumps: BTreeMap<BlockPos, Dir>,
}

/// 谐罐的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TankView {
    /// 档位。
    pub kind: TankKind,
    /// 罐里的谐质。
    pub held: BTreeMap<Kind, u32>,
}

impl EssenceNet {
    /// 只读视图。
    pub fn view(&self) -> NetView {
        NetView {
            terminals: self.terminals.iter().map(|(p, t)| (*p, t.view())).collect(),
            ports: self
                .ports
                .iter()
                .map(|(p, v)| {
                    let view = PortView {
                        kind: v.kind,
                        link: v.link,
                        buffer: v.buf.clone(),
                    };
                    (*p, view)
                })
                .collect(),
            tanks: self
                .tanks
                .iter()
                .map(|(p, t)| {
                    let view = TankView {
                        kind: t.kind,
                        held: t.held.clone(),
                    };
                    (*p, view)
                })
                .collect(),
            pipes: self
                .pipes
                .iter()
                .map(|(p, s)| (*p, s.allow.clone()))
                .collect(),
            pumps: self.pumps.iter().map(|(p, u)| (*p, u.dir)).collect(),
        }
    }
}
