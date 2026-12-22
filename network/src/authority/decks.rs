//! 附着空间在服务端的样子：大环按模拟时间转，载具由物理推着走，都给出此刻的姿态和方块。
//!
//! 大环在开服期间内容不变：在上面挖放、新建、发给客户端都还没有接。载具的推进在 `yard`，
//! 方块变化怎样进交接日志在 `journal`，出发和停车的命令在 `exec_fleet`。
mod journal;
#[cfg(test)]
mod tests;
mod yard;

use anyhow::{anyhow, Result};
use journal::Delta;
use mw_motion::Time;
use mw_ring::Cell;
use mw_save::StateStore;
use mw_session::PlayerId;
use mw_space::{Grid, Hold, Placed};
use mw_space_store::{SaveLedger, Space, SpaceKey, Spaces};
use mw_space_walk::{decode_ring, Ring};
use mw_world::{BlockId, BlockPos, BlockRegistry, ChunkPos, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};

pub(super) use journal::{current_rev, redo, DECKS_DOMAIN};
pub(super) use yard::Land;

/// 跳离载具甲板这么高以内还算在车上，与客户端一致。
const DECK: f64 = 3.0;

/// 一个维度里的全部附着空间。
#[derive(Default)]
pub(super) struct Decks {
    spaces: Spaces,
    rings: BTreeMap<SpaceKey, Ring>,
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
        let mut rings = BTreeMap::new();
        // 首尾相接的才是大环，其余是载具，第一次推进时由车队认领。
        for (key, space) in spaces.iter().filter(|(_, s)| s.wrap().is_some()) {
            let (ring, _) = decode_ring(space.note())
                .ok_or_else(|| anyhow!("attached space {}: bad pose", key.0))?;
            rings.insert(key, ring);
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
        Ok(Self {
            spaces,
            rings,
            ledger,
            rev,
            stamp: 1,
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

    /// 上次以来载具的方块变化。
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
        let mut out = Vec::new();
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

    /// 核心上面坐着的人脚在主世界哪里。
    pub(super) fn seat(&self, key: SpaceKey) -> Option<[f64; 3]> {
        let fleet = &self.yard.as_ref()?.fleet;
        let core = fleet.core(key)?;
        let mid = [
            f64::from(core.x) + 0.5,
            f64::from(core.y) + 1.0,
            f64::from(core.z) + 0.5,
        ];
        Some(fleet.pose(key)?.point_out(mid))
    }

    /// 这个玩家是不是正坐在这辆的驾驶位上，`feet` 是他报的格子坐标。
    pub(super) fn seated(&self, player: PlayerId, key: u32, feet: [f32; 3]) -> bool {
        let Some(yard) = self.yard.as_ref() else {
            return false;
        };
        yard.driven_by(player) == Some(SpaceKey(key)) && self.beside_seat(key, feet, 0.1)
    }

    /// 离这辆的座位各方向都不到 `within` 格。
    pub(super) fn beside_seat(&self, key: u32, feet: [f32; 3], within: f32) -> bool {
        let yard = self.yard.as_ref();
        let core = yard.and_then(|y| y.fleet.core(SpaceKey(key)));
        core.is_some_and(|c| {
            let seat = [c.x as f32 + 0.5, c.y as f32 + 1.0, c.z as f32 + 0.5];
            (0..3).all(|i| (seat[i] - feet[i]).abs() < within)
        })
    }

    /// 停车可能碰到的全部区块。
    pub(super) fn landing(&self, key: SpaceKey) -> BTreeSet<ChunkPos> {
        /// 停车会往四周和上面挪几格找空位，再加摆正时的零头。
        const ROOM: i32 = 6;
        let around = || {
            let fleet = &self.yard.as_ref()?.fleet;
            let (pose, (lo, hi)) = (fleet.pose(key)?, fleet.bounds(key)?);
            let mid = std::array::from_fn(|i| f64::from(lo[i] + hi[i] + 1) / 2.0);
            let wide = (0..3)
                .map(|i| f64::from(hi[i] - lo[i] + 1).powi(2))
                .sum::<f64>()
                .sqrt();
            let reach = (wide / 2.0).ceil() as i32 + ROOM;
            let at = pose.point_out(mid).map(|v| v.floor() as i32);
            let span = |i: usize| {
                (at[i] - reach).div_euclid(CHUNK_SIZE)..=(at[i] + reach).div_euclid(CHUNK_SIZE)
            };
            let mut out = BTreeSet::new();
            for x in span(0) {
                for y in span(1) {
                    out.extend(span(2).map(|z| ChunkPos::new(x, y, z)));
                }
            }
            Some(out)
        };
        around().unwrap_or_default()
    }

    /// 编号对应的空间在 `now_ms` 时的样子。
    pub(super) fn at(&self, key: u32, now_ms: u64) -> Option<Deck<'_>> {
        let key = SpaceKey(key);
        let now = Time::from_ms(i64::try_from(now_ms).ok()?);
        let space = self.spaces.get(key)?;
        let (placed, hold) = match self.rings.get(&key) {
            Some(ring) => (ring.placed(now)?, Ring::HOLD),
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

    /// 全部空间在 `now_ms` 时的样子，按编号升序。
    pub(super) fn all(&self, now_ms: u64) -> impl Iterator<Item = (u32, Deck<'_>)> {
        let keys = self.spaces.iter().map(|(key, _)| key);
        keys.filter_map(move |key| Some((key.0, self.at(key.0, now_ms)?)))
    }

    #[cfg(test)]
    pub(super) fn add_ring(&mut self, ring: Ring, blocks: &[(BlockPos, BlockId)]) -> u32 {
        use mw_ring::RingShape;
        let shape = RingShape::standard();
        let wrap = mw_space_store::Wrap::new(shape.along(), shape.around());
        let key = self.spaces.create(wrap);
        let space = self.spaces.get_mut(key).unwrap();
        for &(at, block) in blocks {
            space.set(at, block);
        }
        self.rings.insert(key, ring);
        key.0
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
