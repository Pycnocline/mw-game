//! 熔星炉的环：整机成形就放上，控制器拆掉、上面又没有玩家盖的东西时收走。和单机同一套规则，见 `mw-forge-ring`。
use super::Decks;
use crate::authority::state::AuthorityState;
use anyhow::{anyhow, ensure, Context, Result};
use mw_forge_ring::{encode_owner, furnish, wrap, Facing, Forge, Owner};
use mw_space_store::SpaceKey;
use mw_space_walk::{encode_ring, Ring};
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
            drop(list);
            return self.drop_orphans();
        }
        let tracked: Vec<_> = list.collect();
        self.decks.structures_seen = Some(changes);
        self.decks.find_orphans(&tracked, |at| factory.knows(at));
        self.decks.forges = tracked
            .iter()
            .filter(|(_, _, formed)| *formed)
            .map(|&(controller, facing, _)| Forge { controller, facing })
            .collect();
        self.decks.reseat();
        self.drop_orphans();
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

    fn drop_orphans(&mut self) {
        if self.decks.orphans.is_empty() {
            return;
        }
        let blocks = match self.physics_blocks() {
            Ok(blocks) => blocks,
            Err(e) => return eprintln!("mw-network: 环收不走：{e:#}"),
        };
        let mut orphans = std::mem::take(&mut self.decks.orphans);
        let ridden = |key: SpaceKey| !self.riders(key.0).is_empty();
        let due = orphans.take_due(&self.decks.spaces, &*blocks, ridden);
        self.decks.orphans = orphans;
        due.into_iter().for_each(|key| self.decks.forget_ring(key));
    }
}

impl Decks {
    /// 记下控制器已经没了的环。控制器所在的区块没载入时不知道还在不在，先留着。
    pub(super) fn find_orphans(
        &mut self,
        tracked: &[(BlockPos, Facing, bool)],
        known: impl Fn(BlockPos) -> bool,
    ) {
        for (key, owner) in &mut self.owners {
            if !owner.check(tracked, &known) {
                continue;
            }
            if let (Some(ring), Some(space)) = (self.rings.get(key), self.spaces.get_mut(*key)) {
                space.set_note(ring_note(ring, Some(*owner)));
            }
        }
        let orphans = (self.owners.iter())
            .filter(|(_, o)| !tracked.iter().any(|(p, ..)| *p == o.controller))
            .filter(|(_, o)| known(o.controller))
            .map(|(&key, _)| key);
        self.orphans.set(orphans);
    }

    /// 换了朝向重搭的熔星炉，留下来的环跟着转过去。
    pub(super) fn reseat(&mut self) {
        for forge in &self.forges {
            let mut owned = self.owners.iter();
            let Some((key, owner)) = owned.find(|(_, o)| o.controller == forge.controller) else {
                continue;
            };
            let ring = forge.ring();
            if self.rings.insert(*key, ring) == Some(ring) {
                continue;
            }
            if let Some(space) = self.spaces.get_mut(*key) {
                space.set_note(ring_note(&ring, Some(*owner)));
            }
        }
    }

    /// 成形了还没有环的。
    pub(super) fn ringless(&self) -> Vec<Forge> {
        let has = |f: &&Forge| self.owners.values().any(|o| o.controller == f.controller);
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
        let owner = Owner::new(forge.controller);
        space.set_note(ring_note(&ring, Some(owner)));
        space.take_changes();
        self.rings.insert(key, ring);
        self.owners.insert(key, owner);
        Ok(key)
    }

    /// 大环在 `now_ms` 时刻的姿态与主世界解析参考系样本（供物理核验复用）。
    pub(in crate::authority) fn ring_sample(
        &self,
        key: u32,
        ms: u64,
    ) -> Option<(mw_space::Placed, mw_physics::FrameSample)> {
        let now = mw_motion::Time::from_ms(i64::try_from(ms).ok()?);
        let k = SpaceKey(key);
        let g = [0.0, -mw_physics::DEFAULT_BASE_GRAVITY, 0.0];
        let shape = mw_space_walk::ring_shape_of(self.spaces.get(k)?);
        self.rings.get(&k)?.frame_sample_for(shape, now, g)
    }

    /// 成形的熔星炉。
    pub(in crate::authority) fn forges(&self) -> &[Forge] {
        &self.forges
    }

    /// 每座环的编号、环心、修订，以及摆放和转动的文本。
    pub(in crate::authority) fn rings(
        &self,
    ) -> impl Iterator<Item = (u32, [f64; 3], u64, Vec<u8>)> + '_ {
        let all = self.rings.iter();
        all.map(|(key, ring)| {
            let note = ring_note(ring, self.owners.get(key).copied());
            (key.0, ring.seat.at, self.ring_revision(*key), note)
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

/// 一座环的摆放、转动和归属，存档和网络都用它。
fn ring_note(ring: &Ring, owner: Option<Owner>) -> Vec<u8> {
    let mut note = encode_ring(ring, None);
    note.extend(owner.into_iter().flat_map(encode_owner));
    note
}
