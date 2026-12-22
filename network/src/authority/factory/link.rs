//! 工厂与信号电路在服务端的交换。规则在 `mw-factory-host` 的 `circuit_link`，这里只搬消息、记日志。
//!
//! 电路给开关件的读数先写交接日志再交给工厂：崩溃重放按时间重跑工厂，却不重跑电路，
//! 少了这些读数，机器的停与开就和崩溃前对不上。工厂给电路的强度不用记，重放之后两边重报一遍。

use super::FactoryHost;
use crate::authority::handoff::Ledger;
use crate::authority::handoff_hook::Part;
use crate::authority::state::{qualify, split_qualified, AuthorityState};
use crate::authority::writers::CIRCUIT;
use anyhow::{anyhow, ensure, Context, Result};
use mw_circuit::PortInput;
use mw_journal::Handoff;
use mw_save::{Reader, StateStore, Writer};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::BlockPos;

/// 日志域名，也是修订的存档域名。
pub(in crate::authority) const DOMAIN: &str = "authority-circuit-link";
/// 日志里表示“那一面没有接线”的强度。
const OPEN: u8 = u8::MAX;

/// 一个维度的电路与工厂交换到哪了。
#[derive(Default)]
pub(in crate::authority) struct Link {
    /// 开服以来是否已经和工厂对上现状。
    joined: bool,
    /// 交给工厂的批数，跨重启稳定。
    rev: u64,
}

impl Link {
    pub(in crate::authority) fn open(store: &mut dyn StateStore) -> Result<Self> {
        let rev = match store.read_state(DOMAIN)? {
            Some(b) => u64::from_le_bytes(
                b.as_slice()
                    .try_into()
                    .map_err(|_| anyhow!("{DOMAIN} 存档域长度不是 8 字节"))?,
            ),
            None => 0,
        };
        Ok(Self { joined: false, rev })
    }

    #[cfg(test)]
    pub(super) fn rev(&self) -> u64 {
        self.rev
    }

    pub(in crate::authority) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        store.write_state(DOMAIN, &self.rev.to_le_bytes())?;
        Ok(())
    }
}

/// 日志里的一条。
enum Note {
    /// 交给工厂的一批读数。
    Inputs(Vec<PortInput>),
    /// 晚于这个世界时刻才生效的读数作废。
    Unhear(u64),
}

const INPUTS: u8 = 0;
const UNHEAR: u8 = 1;

fn encode(inputs: &[PortInput]) -> Vec<u8> {
    let mut w = Writer::new();
    w.u8(INPUTS);
    for i in inputs {
        let [x, y, z] = i.cell;
        w.u64(i.at_ms).pos(BlockPos::new(x, y, z));
        w.u8(i.face).u8(i.level.unwrap_or(OPEN));
    }
    w.finish()
}

fn decode(bytes: &[u8]) -> Result<Note, String> {
    let mut r = Reader::new(bytes);
    match r.u8()? {
        INPUTS => {}
        UNHEAR => return Ok(Note::Unhear(r.u64()?)),
        kind => return Err(format!("不认识的种类 {kind}")),
    }
    let mut out = Vec::new();
    while !r.is_empty() {
        let at_ms = r.u64()?;
        let BlockPos { x, y, z } = r.pos()?;
        let (face, level) = (r.u8()?, r.u8()?);
        out.push(PortInput {
            at_ms,
            cell: [x, y, z],
            face,
            level: (level != OPEN).then_some(level),
        });
    }
    Ok(Note::Inputs(out))
}

impl FactoryHost {
    fn feed_circuit(&mut self, inputs: &[PortInput]) {
        self.state.align_circuit(self.last_ms);
        self.state.feed_circuit(inputs);
    }

    fn unhear_circuit(&mut self, latest_ms: u64) {
        self.state.align_circuit(self.last_ms);
        self.state.unhear_circuit(latest_ms);
    }
}

impl AuthorityState {
    /// 收下工厂那边的变化。要在推进电路之前调用。
    pub(in crate::authority) fn hear_factory(&mut self) -> Result<()> {
        if self.factory.is_some() && !self.circuit.link.joined {
            self.drop_stale_inputs()?;
        }
        let Some(host) = self.factory.as_mut() else {
            return Ok(());
        };
        if !self.circuit.link.joined {
            let site = self.circuit.site_mut();
            host.state.join_circuit(site, host.last_ms);
            self.circuit.link.joined = true;
        } else if host.state.has_circuit_links() {
            let links = host.state.take_circuit_links();
            links.apply(self.circuit.site_mut());
        }
        Ok(())
    }

    /// 重放让工厂走到了电路前面：路上的旧读数作废。先记日志，再次崩溃时重放才不会又用上它们。
    fn drop_stale_inputs(&mut self) -> Result<()> {
        let Some(host) = self.factory.as_mut() else {
            return Ok(());
        };
        host.state.align_circuit(host.last_ms);
        let Some(latest) = host.state.stale_after(self.circuit.site_mut()) else {
            return Ok(());
        };
        let mut w = Writer::new();
        w.u8(UNHEAR).u64(latest);
        self.log_link(w.finish())?;
        let host = self.factory.as_mut().context("factory not mounted")?;
        host.unhear_circuit(latest);
        Ok(())
    }

    fn log_link(&mut self, stage: Vec<u8>) -> Result<()> {
        let host = self.factory.as_ref().context("factory not mounted")?;
        // 记工厂钟而不是世界钟：重放时在工厂走到同一处之后交给它。
        let at = host.clock_ms();
        let rev = self.circuit.link.rev;
        let part = Part {
            name: qualify(DOMAIN, &self.cur_dim),
            pre: rev,
            post: rev + 1,
            stage,
        };
        let who = (PlayerId(CIRCUIT), OpId(rev + 1), at, Digest(0));
        self.log_parts(Ledger::Server, who, Handoff::None, vec![part], &[])?;
        self.circuit.link.rev = rev + 1;
        Ok(())
    }

    /// 把电路在开关件那几面的读数记进日志，再交给工厂。
    pub(in crate::authority) fn tell_factory(&mut self, inputs: &[PortInput]) -> Result<()> {
        if self.factory.is_none() || inputs.is_empty() {
            return Ok(());
        }
        self.log_link(encode(inputs))?;
        let host = self.factory.as_mut().context("factory not mounted")?;
        host.feed_circuit(inputs);
        Ok(())
    }
}

/// 重放用：某个域名（可带 `@维度`）的当前修订。
pub(in crate::authority) fn current_rev(st: &mut AuthorityState, name: &str) -> Result<u64> {
    let (_, dim) = split_qualified(name)?;
    st.in_dim(&dim, |st| st.circuit.link.rev)
}

/// 重放用：把一批读数再交给工厂一次。
pub(in crate::authority) fn redo(
    st: &mut AuthorityState,
    name: &str,
    stage: &[u8],
    post_rev: u64,
) -> Result<()> {
    let (_, dim) = split_qualified(name)?;
    let note = decode(stage).map_err(|e| anyhow!("circuit link: {e}"))?;
    st.in_dim(&dim, |st| {
        ensure!(st.circuit.link.rev + 1 == post_rev, "circuit link replay");
        let host = st.factory.as_mut().context("factory not mounted")?;
        // 不先同步地形：现场也是先收读数，下一次推进才看到方块变化。
        match &note {
            Note::Inputs(inputs) => host.feed_circuit(inputs),
            Note::Unhear(latest) => host.unhear_circuit(*latest),
        }
        st.circuit.link.rev = post_rev;
        Ok(())
    })?
}
