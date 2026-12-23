//! 创造指令凭空放下的现成载具和现成大环（`/vehicle`、`/ring`）。
//!
//! 载具是搭在世界里的普通方块，右键驾驶座才出发；大环是新的附着空间，日志只记摆放，铺面照规则重算。
use super::journal::{Cause, Delta};
use super::Decks;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::bulk::group;
use anyhow::{anyhow, ensure, Context, Result};
use mw_forge_ring::{decorate, pave_shape, GardenRing};
use mw_motion::{Drive, Quat, Seat};
use mw_ring::RingShape;
use mw_session::PlayerId;
use mw_space_store::{Space, SpaceKey, Wrap};
use mw_space_walk::{decode_ring, encode_ring, ring_shape_of, Ring};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry};
use std::collections::BTreeSet;

/// 载具正中离玩家多远，格。最长的飞艇尾巴到这里还有几格。
const AHEAD: i32 = 20;
/// 地不平时最多往上抬多少格。
const LIFT: i32 = 16;

/// 铺好表皮、摆好花草的标准大环。
fn garden_space(skin: [BlockId; 3], blocks: &dyn BlockRegistry) -> Result<Space> {
    let shape = RingShape::standard();
    let wrap = Wrap::new(shape.along(), shape.around()).context("bad ring size")?;
    let mut space = Space::looped(wrap);
    pave_shape(&mut space, shape, skin);
    decorate(&mut space, blocks);
    space.take_changes();
    Ok(space)
}

impl Decks {
    /// 现成大环（不属于任何熔星炉的环）的编号。
    pub(in crate::authority) fn garden_rings(&self) -> Vec<SpaceKey> {
        let owned = |k: &&SpaceKey| self.owners.contains_key(k);
        self.rings.keys().filter(|k| !owned(k)).copied().collect()
    }

    /// 环的中线上离 `from` 最近的一点。大环的环心离甲板很远，下发范围按它算。
    pub(in crate::authority) fn near_rim(&self, key: u32, from: [f32; 3]) -> Option<[f64; 3]> {
        let key = SpaceKey(key);
        let ring = self.rings.get(&key)?;
        let radius = ring_shape_of(self.spaces.get(key)?).radius();
        let axis = ring.seat.turn.apply(Ring::AXIS);
        let rel: [f64; 3] = std::array::from_fn(|i| f64::from(from[i]) - ring.seat.at[i]);
        let along: f64 = (0..3).map(|i| rel[i] * axis[i]).sum();
        let flat: [f64; 3] = std::array::from_fn(|i| rel[i] - axis[i] * along);
        let far = flat.iter().map(|v| v * v).sum::<f64>().sqrt();
        (far > 1.0).then(|| std::array::from_fn(|i| ring.seat.at[i] + flat[i] / far * radius))
    }

    /// 重放一座现成大环的出现。存档里已经有它时保留存下的方块。
    pub(super) fn replay_garden(
        &mut self,
        key: SpaceKey,
        note: Vec<u8>,
        blocks: &dyn BlockRegistry,
    ) -> Result<()> {
        let (ring, _) = decode_ring(&note).context("bad ring in the log")?;
        if !self.rings.contains_key(&key) {
            let skin = GardenRing::ahead([0.0; 3], blocks).map_err(|e| anyhow!(e))?;
            let mut space = garden_space(skin.skin, blocks)?;
            space.set_note(note);
            self.spaces.put(key, space);
        }
        self.rings.insert(key, ring);
        self.logged.insert(key);
        Ok(())
    }
}

impl AuthorityState {
    fn named_blocks(&self) -> Result<mw_world::Registry> {
        crate::save_read::block_registry(self.block_names.iter().map(String::as_str))
    }

    /// 在 `feet` 北边搭一辆现成的载具，地不平时往上抬。`kind` 是图纸编号。
    pub(in crate::authority) fn stock_vehicle(
        &mut self,
        cause: Cause<'_>,
        kind: &str,
        feet: [i32; 3],
    ) -> Result<()> {
        let player: PlayerId = cause.0 .0;
        let plan = mw_vehicle_plan::plan(kind).context("unknown vehicle")?;
        let blocks = self.named_blocks()?;
        // 正面朝南，人从后面看着车头。
        let parts: Vec<([i32; 3], BlockId)> = plan
            .cells()
            .map(|(cell, name)| {
                let south = blocks.lookup(&format!("{name}:south"));
                let id = south.or_else(|| blocks.lookup(name));
                Ok((cell, id.context("the server lacks a vehicle part")?))
            })
            .collect::<Result<_>>()?;
        let free = |b| mw_world::fluid::replaceable(&blocks, b) || blocks.is_liquid(b);
        for up in 0..=LIFT {
            let at = BlockPos::new(feet[0], feet[1] + up, feet[2] - AHEAD);
            let sets: Vec<([i32; 3], BlockId)> = parts
                .iter()
                .map(|&(cell, id)| {
                    let p = at.offset(cell);
                    ([p.x, p.y, p.z], id)
                })
                .collect();
            let around: BTreeSet<_> = sets
                .iter()
                .map(|(p, _)| BlockPos::new(p[0], p[1], p[2]).chunk())
                .collect();
            let world = self.piece_of_world(&around)?;
            let clear = sets.iter().all(|(p, _)| {
                let at = BlockPos::new(p[0], p[1], p[2]);
                world.block(at).is_some_and(free)
            });
            if clear {
                let mine = around.iter().all(|c| self.grants.may_edit(player, *c));
                ensure!(mine, "you may not build here");
                return self.commit_decks(Some(cause), &group(&sets), Vec::new());
            }
        }
        Err(anyhow!("no room for a vehicle here"))
    }

    /// 在 `feet` 北边放下一座现成的大环。
    pub(in crate::authority) fn stock_ring(
        &mut self,
        cause: Cause<'_>,
        feet: [f64; 3],
    ) -> Result<()> {
        let blocks = self.named_blocks()?;
        let ahead = GardenRing::ahead(feet, &blocks).map_err(|e| anyhow!(e))?;
        let now = i64::try_from(self.world.now_ms()).unwrap_or(i64::MAX);
        let ring = Ring {
            seat: Seat {
                at: ahead.center,
                turn: Quat::about([0.0, 1.0, 0.0], ahead.heading),
            },
            drive: Drive::steady(now, 0.0, 1.0 / ahead.lap_seconds),
        };
        let note = encode_ring(&ring, None);
        let mut space = garden_space(ahead.skin, &blocks)?;
        space.set_note(note.clone());
        let decks = &mut self.decks;
        let key = decks.spaces.create(None);
        decks.spaces.put(key, space);
        decks.rings.insert(key, ring);
        decks.logged.insert(key);
        decks.pending.push(Delta::Garden(key, note));
        self.commit_decks(Some(cause), &Default::default(), Vec::new())
    }

    /// 拆掉全部现成大环，上面的方块一起消失。
    pub(in crate::authority) fn clear_garden_rings(&mut self, cause: Cause<'_>) -> Result<()> {
        for key in self.decks.garden_rings() {
            self.decks.forget_ring(key);
            self.decks.pending.push(Delta::Remove(key));
        }
        self.commit_decks(Some(cause), &Default::default(), Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_logged_ring_comes_back_paved_and_a_logged_removal_forgets_it() -> Result<()> {
        let names = ["base:air", "base:grass", "base:dirt", "base:stone"];
        let blocks = crate::save_read::block_registry(names.into_iter())?;
        let ring = Ring {
            seat: Seat {
                at: [0.0, 700.0, -130.0],
                turn: Quat::about([0.0, 1.0, 0.0], 0.5),
            },
            drive: Drive::steady(0, 0.0, 0.01),
        };
        let key = SpaceKey(3);
        let mut decks = Decks::default();
        let appear = Delta::Garden(key, encode_ring(&ring, None));
        decks.apply(vec![appear], &blocks)?;
        assert_eq!(decks.garden_rings(), [key]);
        let top = decks
            .spaces
            .get(key)
            .map(|s| s.get(BlockPos::new(0, -1, 0)));
        assert_eq!(top, blocks.lookup("base:grass"));
        decks.apply(vec![Delta::Remove(key)], &blocks)?;
        assert!(decks.garden_rings().is_empty() && decks.spaces.get(key).is_none());
        Ok(())
    }
}
