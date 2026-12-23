//! 载具和大环上的机器怎么画：登记沿用地上那一套，位置记成口袋坐标，画的时候再摆到世界里。

use super::{RigStands, LOOK_NEAR_MS};
use crate::game::VoxelGame;
use crate::pockets::pocketed;
use mw_fleet::pocket;
use mw_scene::voxel::rig::crowd::Stand;
use mw_world::BlockAccess;

impl VoxelGame {
    /// 各个空间上有造型的机器。
    pub(super) fn deck_stands(&mut self, now_ms: u64) -> Vec<Stand> {
        let mut rigs = std::mem::take(&mut self.dim.deck_rigs);
        self.restage(&mut rigs);
        let host = &self.dim.spaces;
        rigs.chunks.retain(|c, _| {
            let home = pocketed(c.origin());
            home.is_some_and(|(key, _)| host.has(key))
        });
        let mut out = Vec::new();
        if !rigs.chunks.is_empty() {
            let seats = host.seats();
            out = rigs.stands(
                now_ms,
                |_| Some(LOOK_NEAR_MS),
                |at, kind| {
                    let (key, cell) = pocketed(at)?;
                    seats.get(&key)?.seat(cell.offset(kind.corner), kind.span)
                },
                |at, lit_from| {
                    let light = pocketed(at).map_or([0, 255], |(key, cell)| {
                        let lit = lit_from.map(|off| host.lit(key, cell.offset(off)));
                        std::array::from_fn(|i| lit[0][i].max(lit[1][i]))
                    });
                    (self.machine_look(at), light)
                },
            );
        }
        self.dim.deck_rigs = rigs;
        out
    }

    /// 方块变过的区块重数一遍。
    fn restage(&mut self, rigs: &mut RigStands) {
        let changed = self.dim.spaces.take_restaged();
        if changed.is_empty() {
            return;
        }
        let kinds = self.take_kinds();
        for (key, chunk) in changed {
            let at = pocket(key, chunk.origin()).chunk();
            match self.dim.spaces.space(key).and_then(|s| s.chunk_ref(chunk)) {
                Some(cells) => rigs.scan(at, cells, &kinds),
                None => {
                    rigs.chunks.remove(&at);
                }
            }
        }
        self.dim.rigs.kinds = Some(kinds);
    }
}
