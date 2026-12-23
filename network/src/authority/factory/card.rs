//! 以权威主手和箱内样品设名单，重复使用清除。卡不消耗；日志存绝对名单，不在重放时重采样。

use crate::authority::command::CommandReceipt;
use crate::authority::handoff::Ledger;
use crate::authority::handoff_hook::Part;
use crate::authority::state::{qualify, split_qualified, AuthorityState};
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, ensure, Context, Result};
use mw_actions::base::BaseViews;
use mw_actions::reach::{check_aim_within, Sight};
use mw_factory_host::{is_vacuum_card, vacuum_samples, VACUUM_BLOCK};
use mw_save::{Reader, Writer};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{BlockPos, CHUNK_SIZE};

pub(in crate::authority) const DOMAIN: &str = "authority-vacuum-card";

/// 权限已由使用方块入口检查，再核对手持、目标、触达、修订和视线。
pub(in crate::authority) fn check<'a>(
    views: &'a BaseViews<'_>,
    player: PlayerId,
    pos: [i32; 3],
    expect: u64,
) -> Result<Option<&'a str>> {
    let Some(held) = views.player.core(player.0).and_then(|p| p.active().held()) else {
        return Ok(None);
    };
    let key = &views.player.registry().get(held.item).key;
    if !is_vacuum_card(key)
        || views
            .terrain
            .block(pos)
            .is_none_or(|b| Some(b) != views.terrain.block_id(VACUUM_BLOCK))
    {
        return Ok(None);
    }
    let eye = views.eye(player.0).context("missing player")?;
    let boxes = |p: [i32; 3]| {
        if views.terrain.solid(p) {
            vec![mw_world::state::Aabb::FULL]
        } else {
            Vec::new()
        }
    };
    check_aim_within(views.reach(player.0), eye, pos, Sight::Block, &boxes)
        .map_err(|e| anyhow!("card rejected: {e:?}"))?;
    ensure!(
        expect == 0
            || views
                .terrain
                .chunk_rev(pos.map(|c| c.div_euclid(CHUNK_SIZE)))
                == Some(expect),
        "stale vacuum chest"
    );
    Ok(Some(key))
}

impl AuthorityState {
    pub(in crate::authority) fn apply_card(
        &mut self,
        who: (PlayerId, OpId, u64, Digest),
        pos: [i32; 3],
        card: &str,
    ) -> Result<CommandReceipt> {
        self.sync_factory()?;
        let host = self.factory.as_ref().context("factory not mounted")?;
        ensure!(host.state.vacuum.contains(pos), "vacuum chest missing");
        let names = if host.state.vacuum.allow(pos).is_some() {
            None
        } else {
            let mut items = Vec::new();
            if let Some(c) = self.chests.containers.get(pos) {
                ensure!(!c.is_furnace(), "not a chest");
                for slot in c.slots().iter().flatten() {
                    items.push(c.items().get(slot.item).key.clone());
                }
            }
            Some(vacuum_samples(card, items))
        };
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        let mut w = Writer::new();
        w.pos(at).u8(u8::from(names.is_some()));
        if let Some(items) = &names {
            for key in items {
                w.str(key);
            }
        }
        let part = Part {
            name: qualify(DOMAIN, &self.cur_dim),
            pre: host.rev,
            post: host.rev + 1,
            stage: w.finish(),
        };
        let (revision, snapshot) = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("terrain")?;
        let receipt = CommandReceipt {
            chunk: at.chunk(),
            revision,
            placements: snapshot.placements,
        };
        let (player, op, _, digest) = who;
        let now = self.world.now_ms();
        let logged = self.log_parts(
            Ledger::Command,
            (player, op, now, digest),
            mw_journal::Handoff::None,
            vec![part],
            &receipt.encode(),
        )?;
        let host = self.factory.as_mut().unwrap();
        if !host.state.vacuum.set_allow(pos, names) {
            self.void_logged(logged, player, op, now);
            return Err(anyhow!("invalid filter"));
        }
        host.rev += 1;
        Ok(receipt)
    }
}

type Filter = ([i32; 3], Option<Vec<String>>);
fn decode(bytes: &[u8]) -> Result<Filter, String> {
    let mut r = Reader::new(bytes);
    let BlockPos { x, y, z } = r.pos()?;
    let names = match r.u8()? {
        0 if r.is_empty() => None,
        1 => {
            let mut keys = Vec::new();
            while !r.is_empty() {
                keys.push(r.str()?.to_owned());
            }
            Some(keys)
        }
        _ => return Err("invalid vacuum card".into()),
    };
    Ok(([x, y, z], names))
}

pub(in crate::authority) fn redo(
    st: &mut AuthorityState,
    name: &str,
    bytes: &[u8],
    post: u64,
) -> Result<()> {
    let (_, dim) = split_qualified(name)?;
    let (pos, names) = decode(bytes).map_err(|e| anyhow!("vacuum card: {e}"))?;
    st.in_dim(&dim, |st| {
        st.sync_factory()?;
        let host = st.factory.as_mut().context("factory not mounted")?;
        ensure!(
            host.rev + 1 == post && host.state.vacuum.set_allow(pos, names),
            "vacuum card replay"
        );
        host.rev = post;
        Ok(())
    })?
}
