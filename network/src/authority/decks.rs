//! 附着空间在服务端的样子：大环按模拟时间转，载具由物理推着走，都给出此刻的姿态和方块。
//!
//! 大环上的挖放和它的修订在 `ring_edit`。熔星炉的环由 `forge` 在成形时放上、控制器拆掉时收走，
//! 发给客户端见 `decks_query`。载具的推进在 `yard`，方块变化怎样进交接日志在 `journal`，出发和停车的
//! 命令在 `exec_fleet`。
mod cargo;
mod forge;
#[cfg(test)]
mod forge_tests;
mod journal;
mod ring_edit;
#[cfg(test)]
mod ring_edit_tests;
mod seat;
mod strays;
#[cfg(test)]
mod tests;
mod yard;

use anyhow::{anyhow, Result};
use journal::Delta;
use mw_forge_ring::{decode_owner, Forge, Owner};
use mw_motion::Time;
use mw_ring::Cell;
use mw_save::StateStore;
use mw_session::PlayerId;
use mw_space::{Grid, Hold, Placed};
use mw_space_store::{SaveLedger, Space, SpaceKey, Spaces};
use mw_space_walk::{decode_ring, ring_shape_of, Ring};
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub(super) use cargo::carries;
pub(super) use journal::{current_rev, redo, DECKS_DOMAIN};
#[cfg(test)]
pub(super) use ring_edit::{check_place, editable};
pub(super) use ring_edit::{editable_in, ensure_placeable, near_in, Patch};
pub(super) use yard::Land;

/// 跳离载具甲板这么高以内还算在车上，与客户端一致。
const DECK: f64 = 3.0;

/// 一个维度里的全部附着空间。
#[derive(Default)]
pub(super) struct Decks {
    spaces: Spaces,
    rings: BTreeMap<SpaceKey, Ring>,
    /// 属于某座熔星炉的大环，值是控制器位置。
    owners: BTreeMap<SpaceKey, Owner>,
    /// 成形的熔星炉，按位置排序。
    forges: Vec<Forge>,
    /// 上次核对时工厂结构的变化次数。
    structures_seen: Option<u64>,
    /// 打包好的方块，有人要时才打。
    packed: BTreeMap<SpaceKey, Arc<Vec<u8>>>,
    /// 控制器拆掉了、还没收走的环。
    orphans: mw_forge_ring::Orphans,
    /// 每座环改过哪些格子。
    ring_logs: BTreeMap<SpaceKey, ring_edit::Log>,
    /// 日志或存档里已经有的环。
    logged: BTreeSet<SpaceKey>,
    ledger: SaveLedger,
    /// 车队；第一次用到时才建，见 [`Decks::ready`]。
    pub(super) yard: Option<yard::Yard>,
    /// 每次方块变化加一，日志重放据此判断一条记录算没算进存档。
    rev: u64,
    /// 日志和客户端已经知道的载具，以及各自最近一次改动的序号。
    known: BTreeMap<SpaceKey, u64>,
    stamp: u64,
    /// 还没捎给玩家的话：命令为什么没成。
    told: BTreeMap<PlayerId, String>,
    strays: strays::Strays,
    /// 断线或重启前保存的玩家运动状态（含局部坐标、速度与约束）。
    pub(in crate::authority) saved_players: BTreeMap<PlayerId, super::presence::SavedPresence>,
}

/// 某一刻的一个附着空间。
#[derive(Clone, Copy)]
pub(super) struct Deck<'a> {
    space: &'a Space,
    pub(super) placed: Placed,
    pub(super) hold: Hold,
}

/// 附着空间里的一格。
pub(super) enum DeckCell {
    Block(BlockId),
    /// 不在方块数据里的骨架，一直实心。
    Frame,
}

impl Decks {
    /// 读当前作用域的附着空间，没存过就是空的；损坏则拒绝开服，与其他状态域一致。
    pub(super) fn open(store: &mut dyn StateStore, blocks: &dyn BlockRegistry) -> Result<Self> {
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
        let saved_players = super::presence::load_saved(store)?;
        Ok(Self {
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
    pub(super) fn save(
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
        super::presence::save_saved(store, &self.saved_players)?;
        Ok(())
    }

    /// 那一批没能提交：下次全部重写。
    pub(super) fn save_failed(&mut self) {
        self.ledger = SaveLedger::default();
    }

    /// 方块变化的修订。
    pub(super) fn revision(&self) -> u64 {
        self.rev
    }

    /// 车队和它们的方块，成批搬运时一起借出。
    pub(super) fn parts(&mut self) -> Option<(&mut yard::Yard, &mut Spaces)> {
        Some((self.yard.as_mut()?, &mut self.spaces))
    }

    /// 给玩家留一句话，只留最近一句。
    pub(super) fn tell(&mut self, player: PlayerId, why: String) {
        self.told.insert(player, why);
    }

    /// 取走给玩家留的话。
    pub(super) fn untold(&mut self, player: PlayerId) -> Option<String> {
        self.told.remove(&player)
    }

    /// 一辆载具的方块和它们的修订。
    pub(super) fn craft(&self, key: SpaceKey) -> Option<(u64, &Space)> {
        Some((*self.known.get(&key)?, self.spaces.get(key)?))
    }

    /// 方块绕过车队改过，下次用到时重新认领。
    fn forget_yard(&mut self) {
        self.yard = None;
    }

    /// 上次以来载具和大环的方块变化。
    fn take_deltas(&mut self) -> Vec<Delta> {
        if let Some(yard) = &self.yard {
            yard.fleet.write_notes(&mut self.spaces);
        }
        let keys: Vec<SpaceKey> = self
            .spaces
            .iter()
            .filter(|(_, s)| s.wrap().is_none())
            .map(|(k, _)| k)
            .collect();
        let mut out = self.ring_deltas();
        self.known.retain(|k, _| {
            let still = keys.binary_search(k).is_ok();
            if !still {
                out.push(Delta::Remove(*k));
            }
            still
        });
        for key in keys {
            let Some(space) = self.spaces.get_mut(key) else {
                continue;
            };
            let changes = space.take_changes();
            let fresh = !self.known.contains_key(&key);
            if fresh {
                out.push(Delta::Put(key, space.note().to_vec(), space.cells()));
            } else if !changes.is_empty() {
                let cells = changes.into_iter().map(|c| (c.pos, c.new)).collect();
                out.push(Delta::Set(key, cells));
            } else {
                continue;
            }
            self.known.insert(key, self.stamp);
            self.stamp += 1;
        }
        out
    }

    /// 编号对应的空间在 `now_ms` 时的样子。
    pub(super) fn at(&self, key: u32, now_ms: u64) -> Option<Deck<'_>> {
        let key = SpaceKey(key);
        let now = Time::from_ms(i64::try_from(now_ms).ok()?);
        let space = self.spaces.get(key)?;
        let (placed, hold) = match self.rings.get(&key) {
            Some(ring) => {
                let shape = ring_shape_of(space);
                (ring.placed_for(shape, now)?, Ring::hold_for(shape))
            }
            None => {
                let placed = Placed {
                    grid: Grid::Straight,
                    pose: self.yard.as_ref()?.fleet.pose(key)?,
                };
                (placed, Hold::Touch { leave: DECK })
            }
        };
        Some(Deck {
            space,
            placed,
            hold,
        })
    }

    /// 大环在 `now_ms` 时刻的姿态与解析参考系样本（供物理核验复用）。
    pub(in crate::authority) fn ring_sample(
        &self,
        key: u32,
        now_ms: u64,
    ) -> Option<(Placed, mw_physics::FrameSample)> {
        let now = Time::from_ms(i64::try_from(now_ms).ok()?);
        let key = SpaceKey(key);
        let shape = ring_shape_of(self.spaces.get(key)?);
        self.rings.get(&key)?.frame_sample_for(shape, now, [0.0; 3])
    }

    /// 大环的摆放与解析驱动定义（供掉落物等按子步采样解析加速度）。
    pub(in crate::authority) fn ring_def(&self, key: u32) -> Option<Ring> {
        self.rings.get(&SpaceKey(key)).copied()
    }

    /// 非环载具最近一次真实物理步的参考系样本（严禁使用插值姿态 `shown`）。
    pub(in crate::authority) fn craft_sample(&self, key: u32) -> Option<mw_physics::FrameSample> {
        self.yard.as_ref()?.fleet.frame_sample(SpaceKey(key))
    }

    /// 载具驾驶位是否已被其他玩家占用。
    pub(in crate::authority) fn seat_taken_by_other(&self, key: u32, me: PlayerId) -> bool {
        self.yard
            .as_ref()
            .and_then(|y| y.drivers.get(&SpaceKey(key)))
            .is_some_and(|d| d.player != me)
    }

    /// 全部空间在 `now_ms` 时的样子，按编号升序。
    pub(super) fn all(&self, now_ms: u64) -> impl Iterator<Item = (u32, Deck<'_>)> {
        let keys = self.spaces.iter().map(|(key, _)| key);
        keys.filter_map(move |key| Some((key.0, self.at(key.0, now_ms)?)))
    }
}

impl Deck<'_> {
    /// 一格里有什么，坐标可以绕过整圈。
    pub(super) fn cell(&self, p: BlockPos) -> DeckCell {
        let c = Cell {
            u: p.x,
            h: p.y,
            s: p.z,
        };
        match &self.placed.grid {
            Grid::Ring(ring) if ring.is_frame(c) => DeckCell::Frame,
            _ => DeckCell::Block(self.space.get(p)),
        }
    }
}
