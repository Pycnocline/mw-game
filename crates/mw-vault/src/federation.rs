//! 隔离口：连接两张网络。下游网把上游当作一个外部存储，通道与控制器互不合并。

use std::collections::{BTreeMap, BTreeSet};

use crate::media::Medium;
use crate::vault::{Deposit, Vault};
use crate::Key;

/// 网络编号。
pub type NetId = u32;

/// 一个隔离口的设置。
#[derive(Clone, Debug, Default)]
pub struct GateOpts {
    /// 只让这些种类通过，空表示不限。
    pub whitelist: Option<BTreeSet<Key>>,
    /// 单向：下游只能读取，不能向上游存入。
    pub one_way: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateError {
    /// 会形成有向访问环。
    Cycle,
    /// 网络不存在，或已经连着。
    Unknown,
}

#[derive(Default)]
pub struct Federation {
    nets: BTreeMap<NetId, Vault>,
    /// 下游 -> (上游 -> 设置)。
    gates: BTreeMap<NetId, BTreeMap<NetId, GateOpts>>,
}

impl Federation {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_net(&mut self, id: NetId, vault: Vault) {
        self.nets.insert(id, vault);
    }

    pub fn net(&self, id: NetId) -> Option<&Vault> {
        self.nets.get(&id)
    }

    pub fn net_mut(&mut self, id: NetId) -> Option<&mut Vault> {
        self.nets.get_mut(&id)
    }

    /// 从 `from` 出发沿隔离口能到达的网络（含自己），每张只出现一次。
    fn reach(&self, from: NetId) -> BTreeSet<NetId> {
        let mut seen = BTreeSet::from([from]);
        let mut stack = vec![from];
        while let Some(n) = stack.pop() {
            for &up in self.gates.get(&n).into_iter().flat_map(|g| g.keys()) {
                if seen.insert(up) {
                    stack.push(up);
                }
            }
        }
        seen
    }

    /// 接入和重连时拒绝形成有向访问环的连接。
    pub fn connect(&mut self, down: NetId, up: NetId, opts: GateOpts) -> Result<(), GateError> {
        if !self.nets.contains_key(&down) || !self.nets.contains_key(&up) {
            return Err(GateError::Unknown);
        }
        if self.reach(up).contains(&down) {
            return Err(GateError::Cycle);
        }
        self.gates.entry(down).or_default().insert(up, opts);
        Ok(())
    }

    pub fn disconnect(&mut self, down: NetId, up: NetId) {
        if let Some(g) = self.gates.get_mut(&down) {
            g.remove(&up);
        }
    }

    /// 本网经隔离口可达的上游，按编号升序，每张只出现一次，同一来源只计一次。
    fn upstream(&self, net: NetId) -> Vec<(NetId, &GateOpts)> {
        let mut seen = BTreeSet::from([net]);
        let mut out = Vec::new();
        let mut queue = vec![net];
        while let Some(n) = queue.pop() {
            for (&up, opts) in self.gates.get(&n).into_iter().flatten() {
                if seen.insert(up) {
                    out.push((up, opts));
                    queue.push(up);
                }
            }
        }
        out.sort_by_key(|&(id, _)| id);
        out
    }

    fn passes(opts: &GateOpts, key: Key) -> bool {
        opts.whitelist.as_ref().is_none_or(|w| w.contains(&key))
    }

    /// 本网在终端里看到的总量：自己加上沿隔离口可达的每张上游一次。
    pub fn visible(&self, net: NetId, medium: Medium, key: Key) -> u64 {
        let own = self.nets.get(&net).map_or(0, |v| v.total(medium, key));
        own + self
            .upstream(net)
            .into_iter()
            .filter(|(_, o)| Self::passes(o, key))
            .filter_map(|(id, _)| self.nets.get(&id))
            .map(|v| v.total(medium, key))
            .sum::<u64>()
    }

    /// 取出：先自己的存储，再上游，每次只经一条具有完整权限的路径。
    pub fn extract(&mut self, net: NetId, medium: Medium, key: Key, n: u64) -> u64 {
        let mut got = self
            .nets
            .get_mut(&net)
            .map_or(0, |v| v.extract(medium, key, n));
        let ups: Vec<NetId> = self
            .upstream(net)
            .into_iter()
            .filter(|(_, o)| Self::passes(o, key))
            .map(|(id, _)| id)
            .collect();
        for id in ups {
            if got == n {
                break;
            }
            got += self
                .nets
                .get_mut(&id)
                .map_or(0, |v| v.extract(medium, key, n - got));
        }
        got
    }

    /// 存入：先自己的存储，放不下的再试允许写入的上游，仍放不下的留在来源。
    pub fn insert(&mut self, net: NetId, medium: Medium, key: Key, n: u64) -> Deposit {
        let mut out = match self.nets.get_mut(&net) {
            Some(v) => v.insert(medium, key, n),
            None => {
                return Deposit {
                    stored: 0,
                    rest: n,
                    reason: None,
                }
            }
        };
        let ups: Vec<NetId> = self
            .upstream(net)
            .into_iter()
            .filter(|(_, o)| !o.one_way && Self::passes(o, key))
            .map(|(id, _)| id)
            .collect();
        for id in ups {
            if out.rest == 0 {
                break;
            }
            if let Some(v) = self.nets.get_mut(&id) {
                let d = v.insert(medium, key, out.rest);
                out.stored += d.stored;
                out.rest = d.rest;
                out.reason = d.reason;
            }
        }
        out
    }
}
