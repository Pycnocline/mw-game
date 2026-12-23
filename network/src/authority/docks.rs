//! `/dock`：列出本维度的巨构停靠点；`/dock 序号` 传送过去。创造身份随时可去，生存身份要求巨构通电。

use super::state::AuthorityState;
use super::{ServerCommandOutcome, ServerCommandReceipt};
use anyhow::{ensure, Context, Result};
use mw_session::PlayerId;

pub(super) fn run(
    st: &mut AuthorityState,
    player: PlayerId,
    ticket: &[u8; 32],
    pick: Option<u32>,
) -> Result<ServerCommandReceipt> {
    st.sync_factory()?;
    let spots = st
        .factory
        .as_ref()
        .map_or_else(Vec::new, |f| f.dock_spots());
    let (revision, message) = match pick {
        None if spots.is_empty() => (st.srv_world.teleport_revision, "没有停靠点。".to_owned()),
        None => {
            let lines: Vec<_> = spots
                .iter()
                .zip(1..)
                .map(|(d, n)| {
                    let [x, y, z] = d.cell;
                    let off = if d.powered { "" } else { "，未通电" };
                    format!(
                        "{n}. {}（{x} {y} {z}{off}）",
                        name(d.name_key().unwrap_or_default())
                    )
                })
                .collect();
            let message = format!("停靠点（/dock 序号 传送）：{}", lines.join("；"));
            (st.srv_world.teleport_revision, message)
        }
        Some(n) => {
            let spot = (n as usize)
                .checked_sub(1)
                .and_then(|i| spots.get(i))
                .context("no such dock")?;
            ensure!(spot.powered || st.creative(player), "dock is not powered");
            let [x, y, z] = spot.cell;
            let feet = [x as f32 + 0.5, y as f32, z as f32 + 0.5];
            let revision = st
                .srv_world
                .teleport_revision
                .checked_add(1)
                .context("teleport revision exhausted")?;
            arrive(st, player, ticket, feet)?;
            st.srv_world.teleport_revision = revision;
            (
                revision,
                format!("已到{}。", name(spot.name_key().unwrap_or_default())),
            )
        }
    };
    Ok(ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision,
        chunk: None,
        message,
    })
}

/// 停靠点可能很远：先把兴趣范围挪过去、载入脚下的区块，去不成再挪回来。
fn arrive(
    st: &mut AuthorityState,
    player: PlayerId,
    ticket: &[u8; 32],
    feet: [f32; 3],
) -> Result<()> {
    let from = st
        .player_position(player)
        .context("player has not joined")?;
    // 只有按区域授权时才有兴趣范围可挪；准不准去由下面的传送核对。
    st.grants.approach(player, feet);
    let [x, y, z] = feet.map(|v| v.floor() as i32);
    for dy in -1..=2 {
        let chunk = mw_world::BlockPos::new(x, y + dy, z).chunk();
        if st.grants.authorize(ticket, chunk).is_some() {
            // 载不出来的话下面的传送会拒绝。
            let _ = st.ensure_resident(chunk);
        }
    }
    if !st.teleport_player(player, ticket, feet) {
        st.grants.track_position(player, from);
        anyhow::bail!("unsafe destination");
    }
    Ok(())
}

fn name(key: &str) -> &str {
    match key {
        "structure.dock.star_forge_platform" => "地面平台",
        "structure.dock.star_forge_ring_bridge" => "登环桥",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::{hash_ticket, PlayerMove, TerrainModule};
    use mw_runtime::{ModuleSet, WorldConfig};
    use mw_session::PlayerId;
    use mw_world::{BlockId, Chunk, ChunkPos, LocalPos, NameTable};
    use std::sync::Arc;

    #[test]
    fn arriving_moves_the_player_only_onto_clear_ground() -> Result<()> {
        let ticket = [44; 32];
        let me = PlayerId(1);
        let pos = ChunkPos::new(0, 0, 0);
        let names = Arc::new(NameTable::from_names(vec![
            "base:air".into(),
            "base:stone".into(),
        ]));
        let mut chunk = Chunk::default();
        for x in 0..16 {
            for z in 0..16 {
                chunk.set(LocalPos::new(x, 0, z), BlockId(1));
            }
        }
        let mut modules = ModuleSet::new();
        modules.add(TerrainModule::new((*names).clone(), [(pos, chunk)].into()));
        let mut st = AuthorityState::for_test(
            modules.build(WorldConfig::default()).unwrap(),
            names.clone(),
            names,
            Default::default(),
            Default::default(),
        );
        st.spawn = Some([2, 0, 2]);
        st.grants.grant(hash_ticket(&ticket), me, 1, pos)?;
        let scope = crate::dimension::DimScope::main();
        let joined = st.update_presence(&ticket, &scope, Default::default())?;
        // 位姿发布出去之后服务端才认得玩家站在哪。
        st.update_presence(
            &ticket,
            &scope,
            PlayerMove {
                lease: joined.lease,
                sequence: 1,
                pose: Some(joined.pose),
            },
        )?;

        // 落在石头里：拒绝，人不动。
        let before = st.player_position(me).context("joined")?;
        assert!(arrive(&mut st, me, &ticket, [9.5, 0.0, 9.5]).is_err());
        assert_eq!(st.player_position(me), Some(before));

        arrive(&mut st, me, &ticket, [9.5, 1.0, 9.5])?;
        assert_eq!(st.player_position(me), Some([9.5, 1.0, 9.5]));
        Ok(())
    }
}
