//! 爆炸状态的存取。

use super::{BlastHost, Group, Owner};
use anyhow::Result;
use mw_mod_blast::{decode_v1, encode_v1};
use mw_runtime::{Reader, StateStore, Writer};
use mw_session::PlayerId;
use std::collections::BTreeMap;

/// 存储域名：`u32 份数`＋各份 `u64 归属、u32 字节数、base:blast v1 载荷`，按归属升序。
pub(in crate::authority::wildlife) const GROUPS_DOMAIN: &str = "base_blast_groups";

impl Owner {
    /// 存档里代表信号的编号；玩家编号用不到它，见 `writers.rs`。
    const SIGNAL: u64 = u64::MAX;

    fn code(self) -> u64 {
        match self {
            Self::Player(p) => p.0,
            Self::Signal => Self::SIGNAL,
        }
    }

    fn from_code(code: u64) -> Self {
        match code {
            Self::SIGNAL => Self::Signal,
            id => Self::Player(PlayerId(id)),
        }
    }
}

impl BlastHost {
    /// 读不出的部分就此停下，不拒绝开服。
    pub(in crate::authority::wildlife) fn open(
        store: &mut dyn StateStore,
        now_ms: u64,
    ) -> Result<Self> {
        let groups = match store.read_state(GROUPS_DOMAIN)?.as_deref().map(decode) {
            Some(Ok(groups)) => groups,
            Some(Err(e)) => {
                eprintln!("存档里的爆炸状态读不出，已跳过：{e}");
                BTreeMap::new()
            }
            None => BTreeMap::new(),
        };
        let resume = |mut group: Group| {
            group.state.skip_to(now_ms);
            group
        };
        Ok(Self {
            speed: None,
            groups: groups.into_iter().map(|(o, g)| (o, resume(g))).collect(),
            known: None,
        })
    }

    pub(in crate::authority::wildlife) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        let mut w = Writer::new();
        w.u32(self.groups.len() as u32);
        for (owner, group) in &self.groups {
            let bytes = encode_v1(&group.state);
            w.u64(owner.code());
            w.bytes(&bytes);
        }
        store.write_state(GROUPS_DOMAIN, &w.finish())?;
        Ok(())
    }
}

fn decode(bytes: &[u8]) -> Result<BTreeMap<Owner, Group>, String> {
    let mut r = Reader::new(bytes);
    let mut out = BTreeMap::new();
    for _ in 0..r.u32()? {
        let owner = Owner::from_code(r.u64()?);
        let state = decode_v1(r.bytes()?)?;
        let group = Group {
            state,
            ..Group::default()
        };
        out.insert(owner, group);
    }
    if !r.is_empty() {
        return Err("爆炸存档存在多余字节".into());
    }
    Ok(out)
}
