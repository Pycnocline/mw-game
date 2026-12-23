//! 联机时的附着空间：环的方块和转动由服务端给出，这里照服务端的游戏时间摆放。
//!
//! 挖放见 `fleet::online_edit`。成形的熔星炉也在清单里，两道斜环照它们画。
use super::{Rider, SpaceHost, Stash};
use crate::game::VoxelGame;
use glam::{DQuat, DVec3, Quat, Vec3};
use mw_forge_ring::{decode_owner, Facing};
use mw_motion::Time;
use mw_player::{Carried, Look};
use mw_space::Placed;
use mw_space_store::{Space, SpaceKey};
use mw_space_walk::{decode_ring, ring_shape_of};
use mw_stream::SlotMap;
use mw_world::{BlockPos, BlockRegistry, Registry, AIR};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Instant;

/// 差得比这多就直接跳到新的时间，毫秒。
const JUMP_MS: f64 = 1000.0;
/// 每次校对改掉多少误差。网络有快有慢，不全信一次的结果。
const TRUST: f64 = 0.5;
/// 误差在这么长时间里慢慢改完，毫秒。改完之前时间一直往前走，环不会倒转。
const SPREAD_MS: f64 = 1000.0;

/// 服务端的游戏时间，两次校对之间按本机时钟往下算，拒收过期回退帧以免站体倒转。
#[derive(Default)]
pub(super) struct Clock {
    anchor: Option<Anchor>,
    last_server_ms: Option<u64>,
}

#[derive(Clone, Copy)]
struct Anchor {
    at: Instant,
    ms: f64,
    /// 还要慢慢补上的误差，毫秒。
    fix: f64,
}

impl Clock {
    /// 仅当 `server_ms` 不早于已采纳的权威时刻时校对；返回是否采纳。
    fn sync(&mut self, server_ms: u64, received: Instant) -> bool {
        if self.last_server_ms.is_some_and(|prev| server_ms < prev) {
            return false;
        }
        self.last_server_ms = Some(server_ms);
        let told = server_ms as f64;
        let (ms, fix) = match self.anchor.map(|a| a.show(received)) {
            Some(shown) if (told - shown).abs() < JUMP_MS => {
                (shown, ((told - shown) * TRUST).max(-SPREAD_MS + 1.0))
            }
            _ => (told, 0.0),
        };
        self.anchor = Some(Anchor {
            at: received,
            ms,
            fix,
        });
        true
    }

    fn show(&self, now: Instant) -> u64 {
        self.anchor.map_or(0, |a| a.show(now) as u64)
    }
}

impl Anchor {
    fn show(&self, now: Instant) -> f64 {
        let gone = now.saturating_duration_since(self.at).as_secs_f64() * 1000.0;
        self.ms + gone + self.fix * (gone / SPREAD_MS).min(1.0)
    }
}

/// 服务端说有的东西。
#[derive(Default)]
pub(super) struct Told {
    pub clock: Clock,
    pub forges: Vec<(BlockPos, Facing)>,
}

/// 服务端发来的附近大环清单。
#[derive(Clone, Debug)]
pub struct RemoteDecks {
    /// 服务端当时的游戏时间，毫秒。
    pub now_ms: u64,
    /// 清单到达的时刻。
    pub received: Instant,
    /// 每座环的编号，以及摆放、转动和所属熔星炉的文本。
    pub rings: Vec<(u32, Vec<u8>)>,
    /// 成形熔星炉的控制器，和朝向在 `Facing::ALL` 里的序号。
    pub forges: Vec<([i32; 3], u8)>,
}

impl SpaceHost {
    /// 远程局的空表，内容等服务端发来。
    pub(crate) fn remote(registry: &Arc<Registry>, slots: SlotMap) -> Result<Self, String> {
        let mut host = Self::open(
            registry,
            None,
            slots,
            mw_worldgen::dimension::DimensionId::main().as_str(),
            0,
        )?;
        host.told = Some(Told::default());
        Ok(host)
    }

    /// 放进一座环的方块。已经有的只改不同的格子，画面照常只补改过的地方。
    fn fill(&mut self, key: SpaceKey, bytes: &[u8]) -> Result<(), String> {
        let registry = self.registry.clone().ok_or("没有方块表")?;
        let (mut next, missing) = Space::unpack(bytes, &*registry).map_err(|e| e.to_string())?;
        if !missing.is_empty() {
            eprintln!("环上有不认识的方块，按空气显示：{}", missing.join("、"));
        }
        if (self.spaces.get(key)).is_some_and(|old| old.wrap() != next.wrap()) {
            // 换了尺寸就是另一座环，清单会照新的重新摆。
            self.remove_ring(key);
        }
        let Some(old) = self.spaces.get_mut(key) else {
            next.take_changes();
            self.spaces.put(key, next);
            return Ok(());
        };
        for (at, _) in old.cells() {
            if next.get(at) == AIR {
                old.set(at, AIR);
            }
        }
        for (at, block) in next.cells() {
            if old.get(at) != block {
                old.set(at, block);
            }
        }
        Ok(())
    }

    /// 写进服务端给的方块，本机先画、还没有结果的挖放接着画。
    fn settled(
        &mut self,
        key: SpaceKey,
        write: impl FnOnce(&mut Self, SpaceKey) -> Result<(), String>,
    ) -> Result<(), String> {
        self.with_guesses(|guesses, spaces| guesses.withdraw(spaces, key));
        let done = write(self, key);
        self.with_guesses(|guesses, spaces| guesses.recheck(spaces, key));
        done
    }

    /// 改掉服务端说变了的格子，不认识的方块当空气。
    fn patch(&mut self, key: SpaceKey, cells: &[([i32; 3], String)]) -> Result<(), String> {
        let registry = self.registry.clone().ok_or("没有方块表")?;
        let space = self.spaces.get_mut(key).ok_or("还没有这座环")?;
        for ([x, y, z], name) in cells {
            let block = registry.lookup(name).unwrap_or(AIR);
            space.set(BlockPos::new(*x, *y, *z), block);
        }
        Ok(())
    }

    fn listed_ids(&self) -> Vec<SpaceKey> {
        self.spaces
            .iter()
            .filter(|(_, s)| s.wrap().is_some())
            .map(|(k, _)| k)
            .collect()
    }

    /// 照清单增减环。没收到方块的先不放。
    fn list(&mut self, decks: &RemoteDecks) -> Result<(), String> {
        let Some(told) = &mut self.told else {
            return Err("不是远程局".into());
        };
        if !told.clock.sync(decks.now_ms, decks.received) {
            return Ok(());
        }
        told.forges = (decks.forges.iter())
            .filter_map(|&([x, y, z], facing)| {
                let facing = *Facing::ALL.get(usize::from(facing))?;
                Some((BlockPos::new(x, y, z), facing))
            })
            .collect();
        let listed: BTreeSet<SpaceKey> = decks.rings.iter().map(|r| SpaceKey(r.0)).collect();
        for key in self
            .listed_ids()
            .into_iter()
            .filter(|key| !listed.contains(key))
        {
            self.remove_ring(key);
        }
        for (key, note) in &decks.rings {
            let key = SpaceKey(*key);
            if self.spaces.get(key).is_none() {
                continue;
            }
            let (ring, _) = decode_ring(note).ok_or("服务端发来的环读不出")?;
            if self.rings.get(&key) != Some(&ring) {
                self.attach(key, ring)?;
            }
            match decode_owner(note) {
                Some(owner) => self.owners.insert(key, owner),
                None => self.owners.remove(&key),
            };
        }
        Ok(())
    }

    /// 站到一座环的格子坐标上。没有这座环时返回假，什么也不做。
    pub(super) fn put_on_ring(&mut self, key: SpaceKey, feet: Vec3, look: Look) -> bool {
        let Some(placed) = self.placed(key) else {
            return false;
        };
        self.rider = Rider::inside(key, placed);
        self.stash = Some(Stash {
            inner: Carried {
                pos: feet.as_dvec3(),
                previous: feet.as_dvec3(),
                vel: Vec3::ZERO,
                look,
            },
            shown: None,
            on_ground: false,
            crouching: false,
        });
        true
    }

    /// 一座环此刻的样子；载具不算。
    pub(super) fn placed(&self, key: SpaceKey) -> Option<Placed> {
        let now = Time::from_ms(i64::try_from(self.now_ms).ok()?);
        let shape = ring_shape_of(self.spaces.get(key)?);
        self.rings.get(&key)?.placed_for(shape, now)
    }
}

impl VoxelGame {
    /// 收到一座环的全部方块，见 `mw_space_store::Space::pack`。
    pub fn apply_remote_deck_blocks(&mut self, space: u32, blocks: &[u8]) -> Result<(), String> {
        if self.dim.spaces.told.is_none() {
            return Err("不是远程局".into());
        }
        self.dim
            .spaces
            .settled(SpaceKey(space), |host, key| host.fill(key, blocks))
    }

    /// 收到一座环变了的格子和现在的方块名。
    pub fn apply_remote_deck_cells(
        &mut self,
        space: u32,
        cells: &[([i32; 3], String)],
    ) -> Result<(), String> {
        self.dim
            .spaces
            .settled(SpaceKey(space), |host, key| host.patch(key, cells))
    }

    /// 收到附近大环的清单，每次都是完整的一份。
    pub fn apply_remote_decks(&mut self, decks: &RemoteDecks) -> Result<(), String> {
        self.dim.spaces.list(decks)
    }

    /// 换维度：旧维度的环全部收走，画面下一帧撤下。
    pub(crate) fn forget_remote_decks(&mut self) {
        let host = &mut self.dim.spaces;
        host.listed_ids()
            .into_iter()
            .for_each(|key| host.remove_ring(key));
        host.told = Some(Told::default());
    }

    /// 联机时环转到哪一刻，毫秒：服务端的游戏时间。
    pub(crate) fn remote_space_ms(&self) -> u64 {
        let told = self.dim.spaces.told.as_ref();
        told.map_or(0, |t| t.clock.show(Instant::now()))
    }

    /// 站在环上或载具上时，脚下的格子在主世界里的朝向。载具歪得太厉害时人站直，只跟着它转弯。
    pub fn deck_tilt(&self, space: u32, feet: [f32; 3]) -> Option<Quat> {
        let key = SpaceKey(space);
        if let Some(placed) = self.dim.spaces.placed(key) {
            let turn = DQuat::from_array(placed.turn_at(feet.map(f64::from)).0);
            return Some(turn.normalize().as_quat());
        }
        self.dim.spaces.yard.as_ref()?.footing(key)
    }

    /// 环上两点之间沿格子最近的走法：`to` 换成离 `from` 不超过半圈的写法。载具上原样返回。
    pub fn deck_near(&self, space: u32, from: Vec3, to: Vec3) -> Vec3 {
        let (key, s) = (SpaceKey(space), &self.dim.spaces);
        let Some(sp) = s.spaces.get(key).filter(|_| s.rings.contains_key(&key)) else {
            return to;
        };
        let g = mw_space::Grid::Ring(ring_shape_of(sp));
        DVec3::from(g.near(to.as_dvec3().to_array(), from.as_dvec3().to_array())).as_vec3()
    }
}

#[cfg(test)]
mod tests;
