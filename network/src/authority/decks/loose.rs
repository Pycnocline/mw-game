//! 服务端无核心下落体接线：把物理域上报的悬空重力方块簇交给车队，失败退回逐格兜底。
use super::yard::Yard;
use super::Decks;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::bulk::{group, ChunkEdits};
use anyhow::{Context, Result};
use mw_fleet::{decode_note, Outcome};
use mw_mod_physics::{FallMode, Pos};
use mw_space_store::SpaceKey;
use mw_world::{BlockId, BlockPos, BlockRegistry, ChunkPos, AIR};
use std::collections::BTreeSet;

/// 与 `mw-fleet` 附加数据扩展区一致的无核心下落体标记。
const LOOSE_TAG: &[u8] = b"mw:loose\0";

impl Yard {
    /// 这个空间是否由 [`mw_fleet::Fleet::loose`] 创建。
    pub(super) fn is_loose(&self, key: SpaceKey) -> bool {
        self.loose_keys.contains(&key)
    }

    /// 是否有已经停稳、等待放回地面的无核心下落体。
    pub(super) fn has_settled_loose(&self) -> bool {
        self.fleet.wrecks().iter().any(|k| self.is_loose(*k))
    }

    /// 清理已离开车队的下落体编号。
    pub(super) fn prune_loose(&mut self) {
        self.loose_keys.retain(|k| self.fleet.pose(*k).is_some());
    }
}

impl Decks {
    /// 从载具附加数据恢复无核心下落体编号集合。
    pub(super) fn restore_loose_keys(&self, yard: &mut Yard) {
        yard.loose_keys = yard
            .fleet
            .keys()
            .filter(|k| {
                self.spaces
                    .get(*k)
                    .and_then(|s| decode_note(s.note()).ok().flatten())
                    .is_some_and(|n| n.extensions.starts_with(LOOSE_TAG))
            })
            .collect();
    }
}

impl AuthorityState {
    /// 停稳的残骸放回地上，放不下的拆成掉落物。载具残骸只落在人人都能改的区块里，无核心下落体不受领地过滤。
    pub(super) fn clear_wrecks(&mut self, only_loose: bool) -> Result<()> {
        let Some(yard) = self.decks.yard.as_ref() else {
            return Ok(());
        };
        let grants = &self.grants;
        let around: BTreeSet<ChunkPos> = yard
            .fleet
            .wrecks()
            .into_iter()
            .flat_map(|k| {
                let is_loose = yard.is_loose(k);
                self.decks
                    .landing(k)
                    .into_iter()
                    .filter(move |c| is_loose || (!only_loose && grants.everyone_owns(*c)))
            })
            .collect();
        if around.is_empty() {
            return Ok(());
        }
        let mut world = self.piece_of_world(&around)?;
        let blocks = self.deck_blocks()?;
        let pre_poses = self.space_drop_poses();
        let decks = &mut self.decks;
        let yard = decks.yard.as_mut().context("fleet missing")?;
        let free = |b| mw_world::fluid::replaceable(&*blocks, b) || blocks.is_liquid(b);
        let mut out = Outcome::default();
        let cleared = yard
            .fleet
            .clear_wrecks(&mut world, &mut decks.spaces, &yard.catalog, &free);
        yard.prune_loose();
        out.lost = cleared.lost;
        let mut drops = self.missing_space_drops_payload(&pre_poses);
        for parked in cleared.parked {
            self.commit_landed_with_drops(None, &world, &parked.moved, parked.turn, drops.take())?;
        }
        self.settle_with_drops(None, &ChunkEdits::new(), &out, drops)
    }

    /// 启用车队并将重力方块切到刚体真实下落（`FallMode::Bodies`）。
    pub(in crate::authority) fn enable_loose_bodies(&mut self) -> Result<()> {
        self.decks.ready(&self.block_names)?;
        self.wildlife.set_fall_mode(FallMode::Bodies);
        Ok(())
    }

    /// 将物理域本步移交的悬空重力方块簇搬进车队；失败的统一退回 `fall_in_grid`。
    pub(in crate::authority) fn launch_loose(
        &mut self,
        clusters: Vec<Vec<(Pos, BlockId)>>,
    ) -> Result<()> {
        if clusters.is_empty() {
            return Ok(());
        }
        let mut fallback = Vec::new();
        if self.decks.ready(&self.block_names).is_err() {
            fallback.extend(clusters.iter().flat_map(|c| c.iter().map(|&(p, _)| p)));
            self.wildlife.fall_in_grid(&fallback);
            return Ok(());
        }
        for cluster in clusters {
            let cells: Vec<(BlockPos, BlockId)> = cluster
                .iter()
                .map(|&(p, b)| (BlockPos::new(p[0], p[1], p[2]), b))
                .collect();
            let chunks: BTreeSet<ChunkPos> = cells.iter().map(|(p, _)| p.chunk()).collect();
            let Ok(mut world) = self.piece_of_world(&chunks) else {
                fallback.extend(cluster.iter().map(|&(p, _)| p));
                continue;
            };
            let launched = {
                let decks = &mut self.decks;
                let Some(yard) = decks.yard.as_mut() else {
                    fallback.extend(cluster.iter().map(|&(p, _)| p));
                    continue;
                };
                match yard
                    .fleet
                    .loose(&mut world, &mut decks.spaces, &yard.catalog, &cells)
                {
                    Ok(key) => {
                        yard.loose_keys.insert(key);
                        true
                    }
                    Err(_) => false,
                }
            };
            if !launched {
                fallback.extend(cluster.iter().map(|&(p, _)| p));
                continue;
            }
            let air_sets: Vec<(Pos, BlockId)> = cluster.iter().map(|&(p, _)| (p, AIR)).collect();
            self.commit_decks(None, &group(&air_sets), Vec::new())?;
        }
        if !fallback.is_empty() {
            self.wildlife.fall_in_grid(&fallback);
        }
        Ok(())
    }
}
