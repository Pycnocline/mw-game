//! 熔星炉的环：整机成形就放上，控制器拆掉就收走。和单机同一套规则，见 `mw-forge-ring`。
use super::Decks;
use crate::authority::state::AuthorityState;
use anyhow::{anyhow, ensure, Context, Result};
use mw_forge_ring::{encode_owner, furnish, wrap, Facing, Forge};
use mw_space_store::SpaceKey;
use mw_space_walk::encode_ring;
use mw_world::{BlockPos, BlockRegistry};
use std::sync::Arc;

impl AuthorityState {
    /// 让当前维度的环跟上熔星炉。结构没有变化时不做事。每刻在工厂推进以后调用。
    pub(in crate::authority) fn sync_forge_decks(&mut self) {
        let Some(factory) = &self.factory else {
            return;
        };
        let (changes, list) = factory.star_forges();
        if self.decks.structures_seen == Some(changes) {
            return;
        }
        let tracked: Vec<_> = list.collect();
        self.decks.structures_seen = Some(changes);
        self.decks.drop_ownerless(&tracked, |at| factory.knows(at));
        self.decks.forges = tracked
            .iter()
            .filter(|(_, _, formed)| *formed)
            .map(|&(controller, facing, _)| Forge { controller, facing })
            .collect();
        let missing = self.decks.ringless();
        if missing.is_empty() {
            return;
        }
        let names = self.block_names.iter().map(String::as_str);
        let done = crate::save_read::block_registry(names).and_then(|blocks| {
            let mut all = missing.into_iter();
            all.try_for_each(|forge| self.decks.raise(forge, &blocks).map(|_| ()))
        });
        if let Err(e) = done {
            eprintln!("mw-network: 熔星炉的环放不上：{e:#}");
        }
    }
}

impl Decks {
    /// 收走控制器已经没了的环。控制器所在的区块没载入时不知道还在不在，先留着。
    pub(super) fn drop_ownerless(
        &mut self,
        tracked: &[(BlockPos, Facing, bool)],
        known: impl Fn(BlockPos) -> bool,
    ) {
        let gone: Vec<SpaceKey> = (self.owners.iter())
            .filter(|(_, at)| !tracked.iter().any(|(p, ..)| p == *at) && known(**at))
            .map(|(&key, _)| key)
            .collect();
        for key in gone {
            self.spaces.remove(key);
            self.rings.remove(&key);
            self.owners.remove(&key);
            self.packed.remove(&key);
        }
    }

    /// 成形了还没有环的。
    pub(super) fn ringless(&self) -> Vec<Forge> {
        let has = |f: &&Forge| self.owners.values().any(|at| *at == f.controller);
        self.forges.iter().filter(|f| !has(f)).copied().collect()
    }

    pub(super) fn raise(&mut self, forge: Forge, blocks: &dyn BlockRegistry) -> Result<SpaceKey> {
        let wrap = wrap().context("bad ring size")?;
        let key = self.spaces.create(Some(wrap));
        let space = self.spaces.get_mut(key).context("new space is gone")?;
        if let Err(e) = furnish(space, blocks) {
            self.spaces.remove(key);
            return Err(anyhow!(e));
        }
        let ring = forge.ring();
        // 载具和环共用一份存档，读档要靠附加数据认出这是谁的环。
        let mut note = encode_ring(&ring, None);
        note.extend(encode_owner(forge.controller));
        space.set_note(note);
        space.take_changes();
        self.rings.insert(key, ring);
        self.owners.insert(key, forge.controller);
        Ok(key)
    }

    /// 成形的熔星炉。
    pub(in crate::authority) fn forges(&self) -> &[Forge] {
        &self.forges
    }

    /// 每座环的编号、环心，以及摆放和转动的文本。
    pub(in crate::authority) fn rings(
        &self,
    ) -> impl Iterator<Item = (u32, [f64; 3], Vec<u8>)> + '_ {
        let all = self.rings.iter();
        all.map(|(key, ring)| {
            let mut note = encode_ring(ring, None);
            note.extend(
                self.owners
                    .get(key)
                    .into_iter()
                    .flat_map(|at| encode_owner(*at)),
            );
            (key.0, ring.seat.at, note)
        })
    }

    /// 一座环的全部方块，打包一次后留着。
    pub(in crate::authority) fn packed(
        &mut self,
        key: u32,
        names: &[String],
    ) -> Result<Arc<Vec<u8>>> {
        let key = SpaceKey(key);
        ensure!(self.rings.contains_key(&key), "no such ring");
        if let Some(bytes) = self.packed.get(&key) {
            return Ok(bytes.clone());
        }
        let blocks = crate::save_read::block_registry(names.iter().map(String::as_str))?;
        let space = self.spaces.get(key).context("no such ring")?;
        let bytes = Arc::new(space.pack(&blocks));
        self.packed.insert(key, bytes.clone());
        Ok(bytes)
    }
}
