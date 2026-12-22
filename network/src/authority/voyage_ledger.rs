//! 联机远行站点的账：每个维度一处站点和货运时钟，整份存在主维度的 `authority-voyage` 域，
//! 改动整份写进交接日志。规则在 `mw_voyage::station` 与 `freight`。

use super::handoff_hook::Part;
use super::state::AuthorityState;
use anyhow::{anyhow, bail, ensure, Result};
use mw_save::StateStore;
use mw_voyage::freight::PERIOD_MS;
use mw_voyage::station::Station;
use std::collections::BTreeMap;

/// 日志域名，也是存档域名。
pub(super) const DOMAIN: &str = "authority-voyage";
pub(super) type Stations = BTreeMap<String, Station>;

/// 全部维度的远行站点和货运时钟。
#[derive(Default)]
pub(super) struct VoyageHost {
    pub(super) rev: u64,
    pub(super) stations: Stations,
    /// 本次开服之前已经走过的货运时间；世界时钟每次开服从零起。
    base_ms: u64,
    /// 主维度世界时钟，每次推进时记下：换进外域处理命令时读不到主维度。
    pub(super) world_ms: u64,
    pub(super) last_step: u64,
}

impl VoyageHost {
    pub(super) fn open(store: &mut dyn StateStore) -> Result<Self> {
        let mut host = Self::default();
        if let Some(bytes) = store.read_state(DOMAIN)? {
            host.load(&bytes)?;
        }
        Ok(host)
    }

    pub(super) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        // 没用过远行的服务器不多写一个域。
        if self.rev > 0 {
            let bytes = encode(self.rev, self.clock(), &self.stations);
            store.write_state(DOMAIN, &bytes)?;
        }
        Ok(())
    }

    pub(super) fn clock(&self) -> u64 {
        self.base_ms + self.world_ms
    }

    fn load(&mut self, bytes: &[u8]) -> Result<()> {
        let mut rest = bytes;
        let mut take = |n: usize| -> Result<&[u8]> {
            ensure!(rest.len() >= n, "{DOMAIN} 记录截断了");
            let (head, tail) = rest.split_at(n);
            rest = tail;
            Ok(head)
        };
        let rev = u64::from_le_bytes(take(8)?.try_into()?);
        let clock = u64::from_le_bytes(take(8)?.try_into()?);
        let mut stations = Stations::new();
        for _ in 0..take(1)?[0] {
            let len = usize::from(take(1)?[0]);
            let dim = String::from_utf8(take(len)?.to_vec())?;
            let len = u32::from_le_bytes(take(4)?.try_into()?) as usize;
            let station = Station::decode(take(len)?).map_err(|e| anyhow!(e))?;
            stations.insert(dim, station);
        }
        ensure!(rest.is_empty(), "{DOMAIN} 记录长度不对");
        // 存档点之后靠日志找回的账可能比存下的时钟新：时钟不能落在账的后面。
        let booked = stations.values().map(|s| s.freight.next_ms);
        let booked = booked.map(|t| t.saturating_sub(PERIOD_MS)).max();
        self.base_ms = self.base_ms.max(clock).max(booked.unwrap_or(0));
        (self.rev, self.stations) = (rev, stations);
        Ok(())
    }

    /// 换成 `next` 的日志部分。写进日志之后调 [`Self::apply`]。
    pub(super) fn part(&self, next: &Stations) -> Part {
        Part {
            name: DOMAIN.to_owned(),
            pre: self.rev,
            post: self.rev + 1,
            stage: encode(self.rev + 1, self.clock(), next),
        }
    }

    pub(super) fn apply(&mut self, next: Stations) {
        self.rev += 1;
        self.stations = next;
    }
}

fn encode(rev: u64, clock: u64, stations: &Stations) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(rev.to_le_bytes());
    out.extend(clock.to_le_bytes());
    out.push(stations.len() as u8);
    for (dim, station) in stations {
        out.push(dim.len() as u8);
        out.extend(dim.as_bytes());
        let bytes = station.encode();
        out.extend((bytes.len() as u32).to_le_bytes());
        out.extend(bytes);
    }
    out
}

/// 重放日志里的整份账。
pub(super) fn redo(st: &mut AuthorityState, stage: &[u8], post_rev: u64) -> Result<()> {
    st.voyage.load(stage)?;
    if st.voyage.rev != post_rev {
        bail!("domain {DOMAIN} redone to revision {}", st.voyage.rev);
    }
    Ok(())
}
