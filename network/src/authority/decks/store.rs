//! 附着空间的读档与存档，与区块写在同一批次。
use super::{running, Decks, DECKS_DOMAIN};
use anyhow::{anyhow, Result};
use mw_forge_ring::decode_owner;
use mw_save::StateStore;
use mw_space_store::{SaveLedger, Spaces};
use mw_space_walk::decode_ring;
use mw_world::BlockRegistry;
use std::collections::BTreeMap;

impl Decks {
    /// 读当前作用域的附着空间，没存过就是空的；损坏则拒绝开服，与其他状态域一致。
    pub(in crate::authority) fn open(
        store: &mut dyn StateStore,
        blocks: &dyn BlockRegistry,
    ) -> Result<Self> {
        let (spaces, ledger, missing) =
            Spaces::load(store, blocks).map_err(|e| anyhow!("attached spaces: {e}"))?;
        if !missing.is_empty() {
            eprintln!("mw-network: attached spaces skip unknown blocks {missing:?}");
        }
        let (mut rings, mut owners) = (BTreeMap::new(), BTreeMap::new());
        // 首尾相接的才是大环，其余是载具，第一次推进时由车队认领。
        for (key, space) in spaces.iter().filter(|(_, s)| s.wrap().is_some()) {
            let (ring, _) = decode_ring(space.note())
                .ok_or_else(|| anyhow!("attached space {}: bad pose", key.0))?;
            rings.insert(key, ring);
            owners.extend(decode_owner(space.note()).map(|o| (key, o)));
        }
        let rev = match store.read_state(DECKS_DOMAIN)? {
            Some(bytes) => u64::from_le_bytes(
                bytes
                    .as_slice()
                    .try_into()
                    .map_err(|_| anyhow!("{DECKS_DOMAIN}: bad revision"))?,
            ),
            None => 0,
        };
        let saved_players = crate::authority::presence::load_saved(store)?;
        // 车上的设备要重新报给工厂，内容在工厂自己的存档里停放着。
        let mut running = running::Running::default();
        let crafts = spaces.iter().filter(|(_, s)| s.wrap().is_none());
        crafts.for_each(|(key, _)| running.touch(key));
        Ok(Self {
            running,
            spaces,
            logged: rings.keys().copied().collect(),
            rings,
            owners,
            ledger,
            rev,
            stamp: 1,
            saved_players,
            ..Self::default()
        })
    }

    /// 写进与区块同一批次的存档。
    pub(in crate::authority) fn save(
        &mut self,
        store: &mut dyn StateStore,
        blocks: &dyn BlockRegistry,
    ) -> Result<()> {
        if let Some(yard) = &self.yard {
            yard.fleet.write_notes(&mut self.spaces);
        }
        self.spaces
            .save(store, &mut self.ledger, blocks)
            .map_err(|e| anyhow!("attached spaces: {e}"))?;
        if self.rev > 0 {
            store.write_state(DECKS_DOMAIN, &self.rev.to_le_bytes())?;
        }
        crate::authority::presence::save_saved(store, &self.saved_players)?;
        Ok(())
    }

    /// 那一批没能提交：下次全部重写。
    pub(in crate::authority) fn save_failed(&mut self) {
        self.ledger = SaveLedger::default();
    }
}
