//! 服务端的地面设施接线：按区块修订扫描设施方块，整秒结算的结果落到生物台账与地形。
//! 规则全在 `mw_mod_combat::host`（与单机同一份）；这里只读地形快照、写生物与方块。

use super::CombatServer;
use crate::authority::terrain::TerrainSnapshot;
use mw_mod_combat::host::site_of;
use mw_session::PlayerId;
use mw_world::{BlockId, BlockPos, ChunkPos, LocalPos, CHUNK_SIZE};
use std::collections::BTreeMap;

/// 设施扫描的状态：每个区块上次扫描时的修订，以及等着落地的路障损毁。
pub(super) struct SiteScan {
    names: Vec<String>,
    seen: BTreeMap<ChunkPos, u64>,
    broken: Vec<[i32; 3]>,
}

impl SiteScan {
    pub(super) fn new(names: &[String]) -> Self {
        Self {
            names: names.to_vec(),
            seen: BTreeMap::new(),
            broken: Vec::new(),
        }
    }

    pub(super) fn note_broken(&mut self, broken: &[[i32; 3]]) {
        self.broken.extend_from_slice(broken);
    }

    /// 取走待落地的损毁，换成空气的方块编辑。
    pub(super) fn take_broken(&mut self) -> Vec<(BlockPos, BlockId)> {
        self.broken
            .drain(..)
            .map(|[x, y, z]| (BlockPos::new(x, y, z), BlockId(0)))
            .collect()
    }

    fn name(&self, id: BlockId) -> &str {
        self.names.get(id.0 as usize).map_or("", String::as_str)
    }
}

impl CombatServer {
    /// 扫描修订变了的区块，让设施登记与方块一致，再把结算推进到 `now`。
    /// 返回被陷阱击倒的敌怪编号，调用方移除生物。
    pub(super) fn sync_and_settle(
        &mut self,
        terrain: &TerrainSnapshot,
        revs: &BTreeMap<[i32; 3], u64>,
        players: &[(PlayerId, [f32; 3])],
        now: u64,
    ) -> Vec<u64> {
        for (&cp, chunk) in &terrain.chunks {
            let rev = revs.get(&[cp.x, cp.y, cp.z]).copied().unwrap_or(0);
            if self.sites.seen.get(&cp) == Some(&rev) {
                continue;
            }
            self.sites.seen.insert(cp, rev);
            let origin = [cp.x * CHUNK_SIZE, cp.y * CHUNK_SIZE, cp.z * CHUNK_SIZE];
            // 登记在册却不在本区块方块里的设施先撤销，再登记新出现的。
            for (bp, _) in self.host.sites() {
                let local = [0, 1, 2].map(|k| bp[k] - origin[k]);
                if local.iter().any(|v| !(0..CHUNK_SIZE).contains(v)) {
                    continue;
                }
                let id = chunk.get(LocalPos::new(
                    local[0] as u8,
                    local[1] as u8,
                    local[2] as u8,
                ));
                self.host.sync_block(now, bp, self.sites.name(id));
            }
            let ours = |id| site_of(self.sites.name(id)).is_some();
            if !chunk.present().any(ours) {
                continue;
            }
            for x in 0..CHUNK_SIZE as u8 {
                for y in 0..CHUNK_SIZE as u8 {
                    for z in 0..CHUNK_SIZE as u8 {
                        let id = chunk.get(LocalPos::new(x, y, z));
                        let name = self.sites.name(id);
                        if site_of(name).is_some() {
                            let at = [
                                origin[0] + i32::from(x),
                                origin[1] + i32::from(y),
                                origin[2] + i32::from(z),
                            ];
                            self.host.sync_block(now, at, name);
                        }
                    }
                }
            }
        }
        let cells: Vec<(u64, [i32; 3])> = players
            .iter()
            .map(|&(id, f)| (id.0, f.map(|v| v.floor() as i32)))
            .collect();
        self.host
            .settle(now, &cells)
            .killed
            .into_iter()
            .map(|(id, _)| id)
            .collect()
    }
}
