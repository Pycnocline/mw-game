//! 服务端的车队：物理和单机同一套 `mw-fleet`，地形读快照，方块变化经交接日志落地。
use super::Decks;
use crate::authority::block_table::{packs, reference};
use crate::authority::death_scatter::table_index;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::bulk::{group, ChunkEdits};
use crate::authority::terrain::{TerrainEvent, TerrainSnapshot, TERRAIN_ID};
use crate::authority::writers;
use anyhow::{anyhow, Context, Result};
use mw_fleet::{Catalog, Controls, Fleet, Lost, Moved, Outcome, Place, SpaceKey, Tune};
use mw_runtime::action::ResKey;
use mw_session::PlayerId;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, World, AIR};
use mw_worldgen::Palette;
use std::collections::{BTreeMap, BTreeSet};

/// 这么久没收到驾驶输入就当松手，毫秒。
const HANDS_OFF_MS: u64 = 1000;
/// 残骸隔多久试一次放回地上，毫秒。
const CLEAR_EVERY_MS: u64 = 1000;
/// 驾驶员离座位这么远就不算在开了，格。
const AWAY: f64 = 6.0;

/// 谁在开。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::authority) struct Driver {
    pub(in crate::authority) player: PlayerId,
    heard_ms: u64,
}

/// 一个维度的车队。
pub(in crate::authority) struct Yard {
    pub(in crate::authority) fleet: Fleet,
    pub(in crate::authority) catalog: Catalog,
    pub(in crate::authority) drivers: BTreeMap<SpaceKey, Driver>,
    /// 地形流水读到第几条。
    seen: Option<u64>,
}

/// 只读的地形快照，按区块取方块。
pub(in crate::authority) struct Land<'a>(pub(in crate::authority) &'a TerrainSnapshot);

impl BlockAccess for Land<'_> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        Some(self.0.chunks.get(&pos.chunk())?.get(pos.local()))
    }

    fn chunk_ref(&self, pos: ChunkPos) -> Option<&Chunk> {
        self.0.chunks.get(&pos)
    }
}

/// 每种方块在载具上的样子，按存档编号。
fn catalog(names: &[String]) -> Result<Catalog> {
    let known = reference()?;
    let mut terrain = mw_world::Registry::new();
    Palette::register(&mut terrain).map_err(|e| anyhow!("terrain palette: {e}"))?;
    // 地形和矿石连成大片时是地面，不会被带走，与单机同一条规矩。
    let natural = |id: BlockId| {
        known
            .def(id)
            .is_some_and(|d| terrain.lookup(&d.name).is_some() || d.name.starts_with("base:ore_"))
    };
    let ids: Vec<_> = names.iter().map(|n| known.lookup(n)).collect();
    let base = Catalog::read(known, known.len(), natural).renumbered(&ids);
    // 机器这类玩法包方块另有登记表；不补上就会被留在地上。
    let packs = packs()?;
    let theirs: Vec<_> = names.iter().map(|n| packs.lookup(n)).collect();
    let more = Catalog::read(packs, packs.len(), |_| false).renumbered(&theirs);
    Ok(base.patched(&more, |id| ids[id.0 as usize].is_none()))
}

impl Yard {
    pub(in crate::authority) fn open(names: &[String]) -> Result<Self> {
        Ok(Self {
            fleet: Fleet::new(Tune::default()),
            catalog: catalog(names)?,
            drivers: BTreeMap::new(),
            seen: None,
        })
    }

    /// 地形改过的地方告诉物理。
    fn observe(&mut self, terrain: &TerrainSnapshot) {
        let events = self.seen.and_then(|seq| terrain.log.since(seq));
        for e in events.into_iter().flatten() {
            if let TerrainEvent::Edited { at, .. } = e {
                self.fleet.ground_changed(at);
            }
        }
        self.seen = Some(terrain.log.end());
    }

    /// `player` 正在开的那辆。
    pub(in crate::authority) fn driven_by(&self, player: PlayerId) -> Option<SpaceKey> {
        let mut all = self.drivers.iter();
        all.find_map(|(k, d)| (d.player == player).then_some(*k))
    }

    /// 坐上去，原来开的那辆松手。
    pub(in crate::authority) fn seat(&mut self, key: SpaceKey, player: PlayerId, now_ms: u64) {
        self.leave(player);
        let heard_ms = now_ms;
        self.drivers.insert(key, Driver { player, heard_ms });
    }

    /// 离开驾驶位，车拉手刹。
    pub(in crate::authority) fn leave(&mut self, player: PlayerId) {
        while let Some(key) = self.driven_by(player) {
            self.drivers.remove(&key);
            self.fleet.control(key, Controls::default());
        }
    }

    /// 驾驶员的按键。
    pub(in crate::authority) fn steer(&mut self, player: PlayerId, c: Controls, now_ms: u64) {
        if let Some(key) = self.driven_by(player) {
            if let Some(d) = self.drivers.get_mut(&key) {
                d.heard_ms = now_ms;
            }
            self.fleet.control(key, c);
        }
    }
}

impl Decks {
    /// 有没有载具。
    pub(in crate::authority) fn any_craft(&self) -> bool {
        self.spaces.iter().any(|(_, s)| s.wrap().is_none())
    }

    /// 载具上的一点此刻在主世界哪一格。大环不算载具。
    pub(in crate::authority) fn craft_point(
        &self,
        key: SpaceKey,
        at: [f64; 3],
    ) -> Option<[i32; 3]> {
        let pose = self.yard.as_ref()?.fleet.pose(key)?;
        Some(pose.point_out(at).map(|v| v.floor() as i32))
    }

    /// 需要时才建车队：没有载具的服务器不付这份开销。
    pub(in crate::authority) fn ready(&mut self, names: &[String]) -> Result<&mut Yard> {
        if self.yard.is_none() {
            let mut yard = Yard::open(names)?;
            let bad = yard.fleet.restore(&self.spaces, &yard.catalog);
            if !bad.is_empty() {
                eprintln!("mw-network: {} 辆载具读不懂，原样留在存档里", bad.len());
            }
            self.known = yard.fleet.keys().map(|k| (k, self.stamp)).collect();
            self.stamp += 1;
            self.yard = Some(yard);
        }
        self.yard.as_mut().context("fleet missing")
    }
}

impl AuthorityState {
    /// 载具推进到世界时钟：撞碎的掉在地上，停稳的残骸放回地形。
    pub(in crate::authority) fn step_fleet(&mut self) -> Result<()> {
        if self.world.now_ms() % CLEAR_EVERY_MS < u64::from(self.world.tick_ms()) {
            self.return_strays()?;
        }
        if !self.decks.any_craft() {
            return Ok(());
        }
        self.decks.ready(&self.block_names)?;
        let now = self.world.now_ms();
        self.check_drivers(now);
        let (_, terrain) = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("missing terrain snapshot")?;
        let decks = &mut self.decks;
        let yard = decks.yard.as_mut().context("fleet missing")?;
        yard.observe(terrain);
        // 撞坏地形的开关在服务端一直关着，所以不会有要拆的地形。
        let out = yard
            .fleet
            .step(&Land(terrain), &mut decks.spaces, &yard.catalog, now);
        yard.drivers.retain(|k, _| yard.fleet.core(*k).is_some());
        if !(out.lost.is_empty() && out.gone.is_empty() && out.split.is_empty()) {
            self.settle(None, &ChunkEdits::new(), &out)?;
        }
        if now % CLEAR_EVERY_MS < u64::from(self.world.tick_ms()) {
            self.clear_wrecks()?;
        }
        Ok(())
    }

    /// 掉线、走远的人不再算在开，太久没动静的当松手。
    fn check_drivers(&mut self, now: u64) {
        let Some(yard) = self.decks.yard.as_ref() else {
            return;
        };
        let (mut gone, mut idle) = (Vec::new(), Vec::new());
        for (&key, d) in &yard.drivers {
            let near = self.player_position(d.player).is_some_and(|feet| {
                self.decks.seat(key).is_some_and(|seat| {
                    let far = |i: usize| (f64::from(feet[i]) - seat[i]).powi(2);
                    (0..3).map(far).sum::<f64>() < AWAY * AWAY
                })
            });
            if !near {
                gone.push(d.player);
            } else if now.saturating_sub(d.heard_ms) > HANDS_OFF_MS {
                idle.push(key);
            }
        }
        if let Some(yard) = self.decks.yard.as_mut() {
            gone.into_iter().for_each(|p| yard.leave(p));
            for key in idle {
                yard.fleet.control(key, Controls::default());
            }
        }
    }

    /// 停稳的残骸放回地上，放不下的拆成掉落物。只落在人人都能改的区块里。
    fn clear_wrecks(&mut self) -> Result<()> {
        let Some(yard) = self.decks.yard.as_ref() else {
            return Ok(());
        };
        let around: BTreeSet<ChunkPos> = yard
            .fleet
            .wrecks()
            .into_iter()
            .flat_map(|k| self.decks.landing(k))
            .filter(|c| self.grants.everyone_owns(*c))
            .collect();
        if around.is_empty() {
            return Ok(());
        }
        let mut world = self.piece_of_world(&around)?;
        let blocks = self.deck_blocks()?;
        let decks = &mut self.decks;
        let yard = decks.yard.as_mut().context("fleet missing")?;
        let free = |b| mw_world::fluid::replaceable(&*blocks, b) || blocks.is_liquid(b);
        let mut out = Outcome::default();
        let cleared = yard
            .fleet
            .clear_wrecks(&mut world, &mut decks.spaces, &yard.catalog, &free);
        out.lost = cleared.lost;
        for parked in cleared.parked {
            self.commit_landed(None, &world, &parked.moved, parked.turn)?;
        }
        self.settle(None, &ChunkEdits::new(), &out)
    }

    /// 从快照里抄出几个区块，成批搬方块时当作整个世界。没抄进来的当没加载，也就碰不到。
    pub(in crate::authority) fn piece_of_world(
        &self,
        chunks: &BTreeSet<ChunkPos>,
    ) -> Result<World> {
        let (_, terrain) = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("missing terrain snapshot")?;
        let mut world = World::default();
        for c in chunks {
            if let Some(chunk) = terrain.chunks.get(c) {
                world.insert_chunk(*c, chunk.clone());
            }
        }
        Ok(world)
    }

    /// 撞碎的方块变成掉落物，规则与爆炸相同。
    pub(in crate::authority) fn spill(&mut self, lost: &[Lost]) -> Result<()> {
        for l in lost {
            let name = self.block_names.get(l.block.0 as usize);
            let item = name
                .and_then(|n| mw_sandbox::mapping::drop_for_block(self.players.registry(), n))
                .and_then(|item| table_index(self, &ResKey::plain(item)));
            if let Some(item) = item {
                let at = l.at.map(|v| v.floor() as i32);
                self.land_spoil_as(writers::FLEET, at, (item, 1))?;
            }
        }
        Ok(())
    }
}

/// 搬运清单换成地形改动：搬走的格子变空气，搬到的格子读搬完以后的世界。
pub(super) fn landed(world: &World, moved: &[Moved]) -> ChunkEdits {
    let mut sets = Vec::new();
    for m in moved {
        for place in [m.from, m.to] {
            if let Place::World(p) = place {
                sets.push(([p.x, p.y, p.z], world.block(p).unwrap_or(AIR)));
            }
        }
    }
    group(&sets)
}
