//! 附着空间（大环/载具/船舱）掉落物碰撞解析、坐标换算与跨空间拾取校验。

use super::act_views::{stack_of, DropsSnap};
use super::block_table::BlockTable;
use super::decks::{DeckCell, Decks};
use super::state::AuthorityState;
use anyhow::{anyhow, bail, Result};
use mw_mod_drops::{DropEnv, DropLocation, DropsSnapshot, Field, SpaceResolver, DROPS_ID};
use mw_motion::Time;
use mw_physics::{frame_sample_for_placed, FrameSample, DEFAULT_BASE_GRAVITY};
use mw_runtime::action::{Pin, Scope};
use mw_session::PlayerId;
use mw_space_store::SpaceKey;
use mw_space_walk::Ring;
use mw_world::{BlockId, BlockPos};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

/// 单个附着空间的只读体素快照。
struct SpaceCellField {
    cells: BTreeMap<[i32; 3], BlockId>,
    table: Arc<BlockTable>,
}

impl Field for SpaceCellField {
    fn solid(&self, cell: [i32; 3]) -> bool {
        self.cells
            .get(&cell)
            .is_some_and(|&id| self.table.is_solid(id))
    }

    fn wet(&self, cell: [i32; 3]) -> bool {
        self.cells.get(&cell).is_some_and(|&id| {
            self.table
                .name(id)
                .is_some_and(|name| name == "base:water" || name.ends_with(":water"))
                || self.table.submerged_in(id).is_some()
        })
    }

    fn flow(&self, _cell: [i32; 3]) -> [f32; 2] {
        [0.0; 2]
    }
}

enum CachedMotion {
    Ring(Ring),
    Craft(FrameSample),
}

struct CachedSpace {
    field: Arc<SpaceCellField>,
    gravity_outer: [f64; 3],
    motion: CachedMotion,
}

/// 按维度与空间编号解析舱内碰撞面与参考系加速度。
#[derive(Clone, Default)]
pub(in crate::authority) struct ServerSpaceDrops(Arc<RwLock<BTreeMap<(String, u32), CachedSpace>>>);

impl ServerSpaceDrops {
    /// 同步本维度当前全部活跃附着空间（供舱内掉落物推进前读取）。
    pub(super) fn sync(
        &self,
        dim: &str,
        decks: &Decks,
        table: &Arc<BlockTable>,
        now_ms: u64,
        locations: impl IntoIterator<Item = DropLocation>,
    ) {
        let mut wanted = BTreeMap::<u32, ()>::new();
        for loc in locations {
            if loc.dim == dim {
                if let Some(id) = loc.space {
                    wanted.insert(id, ());
                }
            }
        }
        let Ok(mut map) = self.0.write() else {
            return;
        };
        map.retain(|(d, id), _| d != dim || wanted.contains_key(id));
        for id in wanted.into_keys() {
            let Some(deck) = decks.at(id, now_ms) else {
                map.remove(&(dim.to_owned(), id));
                continue;
            };
            let mut cells = BTreeMap::new();
            let space_cells = decks
                .craft(SpaceKey(id))
                .map(|(_, s)| s.cells())
                .or_else(|| decks.ring(SpaceKey(id)).map(|(_, s)| s.cells()));
            if let Some(list) = space_cells {
                for (at, block) in list {
                    if let DeckCell::Block(id) = deck.cell(at) {
                        cells.insert([at.x, at.y, at.z], id);
                    } else {
                        cells.insert([at.x, at.y, at.z], block);
                    }
                }
            }
            let (gravity_outer, motion) = if let Some(ring) = decks.ring_def(id) {
                ([0.0; 3], CachedMotion::Ring(ring))
            } else {
                let g = [0.0, -DEFAULT_BASE_GRAVITY, 0.0];
                let sample = decks.craft_sample(id).unwrap_or_else(|| {
                    frame_sample_for_placed(now_ms, &deck.placed, g, [0.0; 3], [0.0; 3])
                });
                (g, CachedMotion::Craft(sample))
            };
            map.insert(
                (dim.to_owned(), id),
                CachedSpace {
                    field: Arc::new(SpaceCellField {
                        cells,
                        table: Arc::clone(table),
                    }),
                    gravity_outer,
                    motion,
                },
            );
        }
    }
}

impl SpaceResolver for ServerSpaceDrops {
    fn resolve(&self, loc: &DropLocation, now_ms: u64) -> Option<(Arc<dyn Field>, DropEnv)> {
        let space_id = loc.space?;
        let map = self.0.read().ok()?;
        let cached = map.get(&(loc.dim.clone(), space_id))?;
        let sample = match cached.motion {
            CachedMotion::Ring(ring) => {
                let time = Time::from_ms(i64::try_from(now_ms).ok()?);
                ring.frame_sample(time, cached.gravity_outer)?.1
            }
            CachedMotion::Craft(sample) => sample,
        };
        Some((
            Arc::clone(&cached.field) as Arc<dyn Field>,
            DropEnv::vacuum(sample),
        ))
    }
}

/// 将掉落物局部坐标转换为外层世界毫米坐标（用于兴趣区块与发布归属）。
pub(super) fn outer_pos_mm(
    decks: &Decks,
    dim: &str,
    loc: &DropLocation,
    local_pos: [f32; 3],
    now_ms: u64,
) -> Option<[i32; 3]> {
    let outer = match loc.space {
        Some(space_id) if loc.dim == dim => {
            let deck = decks.at(space_id, now_ms)?;
            deck.placed.point_out(local_pos.map(f64::from))
        }
        Some(_) => return None,
        None => local_pos.map(f64::from),
    };
    let mm = outer.map(|p| (p * 1000.0).floor());
    mm.iter()
        .all(|&n| n >= f64::from(i32::MIN) && n <= f64::from(i32::MAX))
        .then(|| mm.map(|n| n as i32))
}

/// 计算局部浮点坐标到毫米整数坐标。
pub(super) fn local_pos_mm(pos: [f32; 3]) -> Option<[i32; 3]> {
    let mm = pos.map(|p| (f64::from(p) * 1000.0).floor());
    mm.iter()
        .all(|&n| n >= f64::from(i32::MIN) && n <= f64::from(i32::MAX))
        .then(|| mm.map(|n| n as i32))
}

/// 检查空间内 `from` 到 `to` 直线是否被实心方块遮挡（步进采样）。
pub(super) fn space_occluded(
    decks: &Decks,
    table: &BlockTable,
    space_id: u32,
    from: [f32; 3],
    to: [f32; 3],
    now_ms: u64,
) -> bool {
    let Some(deck) = decks.at(space_id, now_ms) else {
        return true;
    };
    let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let steps = (len * 4.0).ceil() as i32;
    for i in 1..steps {
        let t = i as f32 / steps as f32;
        let p = BlockPos::new(
            (from[0] + d[0] * t).floor() as i32,
            (from[1] + d[1] * t).floor() as i32,
            (from[2] + d[2] * t).floor() as i32,
        );
        match deck.cell(p) {
            DeckCell::Frame => return true,
            DeckCell::Block(id) if table.is_solid(id) => return true,
            DeckCell::Block(_) => {}
        }
    }
    false
}

/// 拾取前置校验：同空间隔离、可达距离、舱壁遮挡与外层授权坐标计算。
pub(super) fn plan_pickup(
    st: &AuthorityState,
    player: PlayerId,
    drop_id: u64,
    expect_drop_rev: u64,
    expect: &mut Vec<Pin>,
) -> Result<(DropsSnap, [i32; 3], [f32; 3])> {
    if expect_drop_rev != 0 {
        expect.push(Pin {
            scope: Scope::whole(DROPS_ID),
            rev: expect_drop_rev,
        });
    }
    let (rev, snapshot) = st
        .world
        .snapshot_of::<DropsSnapshot>(DROPS_ID)
        .ok_or_else(|| anyhow!("drops unavailable"))?;
    let view = snapshot
        .drops
        .binary_search_by_key(&drop_id, |d| d.id)
        .ok()
        .map(|i| &snapshot.drops[i])
        .ok_or_else(|| anyhow!("drop missing"))?;
    let loc = snapshot.location_of(drop_id);
    let dim = st.cur_dim.as_str();
    let aboard = st.aboard(player);
    let player_loc = match aboard {
        Some(a) => DropLocation::in_space(dim, a.space),
        None => DropLocation::with_frame(dim, None, mw_mod_drops::DEFAULT_FRAME),
    };
    if !loc.same_space(&player_loc) {
        bail!("drop in different space");
    }
    let mut pile = stack_of(view, &st.items, st.players.registry())
        .ok_or_else(|| anyhow!("drop item unknown"))?;
    let local_feet = match aboard {
        Some(a) => a.feet,
        None => st
            .player_position(player)
            .or_else(|| {
                st.players
                    .state
                    .core(player.0)
                    .map(|c| c.pose.pos.map(|v| v as f32))
            })
            .ok_or_else(|| anyhow!("player missing"))?,
    };
    let outer_mm = outer_pos_mm(&st.decks, dim, &loc, pile.pos, st.world.now_ms())
        .ok_or_else(|| anyhow!("drop space missing"))?;
    let auth_cell = outer_mm.map(|v| v.div_euclid(1000));
    if let Some(space_id) = loc.space {
        let eye = [local_feet[0], local_feet[1] + 1.62, local_feet[2]];
        if space_occluded(
            &st.decks,
            &st.block_table,
            space_id,
            eye,
            pile.pos,
            st.world.now_ms(),
        ) {
            bail!("drop occluded");
        }
        // `mw_actions::base` 按局部位置核对距离：舱内掉落用舱内坐标对齐到玩家脚底坐标系。
        let outer_feet = st
            .player_position(player)
            .or_else(|| {
                st.players
                    .state
                    .core(player.0)
                    .map(|c| c.pose.pos.map(|v| v as f32))
            })
            .ok_or_else(|| anyhow!("player missing"))?;
        let offset = [
            outer_feet[0] - local_feet[0],
            outer_feet[1] - local_feet[1],
            outer_feet[2] - local_feet[2],
        ];
        pile.pos = [
            pile.pos[0] + offset[0],
            pile.pos[1] + offset[1],
            pile.pos[2] + offset[2],
        ];
    }
    Ok((DropsSnap::new(Some(pile), rev), auth_cell, local_feet))
}
