//! 库网手持工具的联机一侧：探针读数、染色器、晶体切割刀。扳手拆除走 `tool_use` 的挖掘。
//! 对方块做什么的规则在 `mw-vault-host`，与单机同一份。

use super::fishing::Used;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use super::CommandReceipt;
use anyhow::{anyhow, Context, Result};
use mw_actions::base::BaseViews;
use mw_actions::reach::{check_aim, Sight};
use mw_session::PlayerId;
use mw_vault_host::tools;
use mw_world::{BlockId, BlockPos, ChunkPos, CHUNK_SIZE};

/// 主手拿着库网工具点着对得上的方块时接手；其余返回 `None`。
pub(super) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [i32; 3],
) -> Result<Option<Used>> {
    let core = views.player.core(player.0).context("player missing")?;
    let Some(held) = core.active().held() else {
        return Ok(None);
    };
    let tool = views.player.registry().get(held.item).key.as_str();
    if ![tools::PROBE, tools::PAINTER, tools::CUTTER].contains(&tool) {
        return Ok(None);
    }
    let name = views
        .terrain
        .block(pos)
        .and_then(|b| st.block_names.get(b.0 as usize))
        .cloned()
        .unwrap_or_default();
    // 要换成的方块名和要告诉本人的话。
    let (next, line) = match tool {
        tools::PROBE if name.starts_with("base:vault_") => (None, None),
        tools::CUTTER => match tools::recut(&name) {
            Some(next) => (Some(next.to_owned()), Some("已切割".to_owned())),
            None => return Ok(None),
        },
        tools::PAINTER => match tools::repaint(&name) {
            Some((next, shade)) => (Some(next), Some(painted(shade))),
            None => return Ok(None),
        },
        _ => return Ok(None),
    };
    let eye = views.eye(player.0).context("player missing")?;
    check_aim(eye, pos, Sight::Block, &|p| views.terrain.solid(p))
        .map_err(|r| anyhow!("rejected: {r:?}"))?;
    let line = match next {
        Some(next) => {
            let id = st.block_names.iter().position(|n| *n == next);
            let id = BlockId(u32::try_from(id.context("block not registered")?)?);
            let at = BlockPos::new(pos[0], pos[1], pos[2]);
            anyhow::ensure!(st.land_block_edits(vec![(at, id)]), "rejected: edit");
            line
        }
        None => {
            st.sync_factory()?;
            st.factory.as_mut().and_then(|f| f.vault_probe(pos))
        }
    };
    if let Some(line) = line {
        st.chat.tell(player, line)?;
    }
    let [x, y, z] = pos.map(|v| v.div_euclid(CHUNK_SIZE));
    let (revision, t) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("terrain unavailable")?;
    Ok(Some(Used::Quiet(CommandReceipt {
        chunk: ChunkPos::new(x, y, z),
        revision,
        placements: t.placements,
    })))
}

fn painted(shade: &str) -> String {
    let color = match shade {
        "red" => "赤",
        "orange" => "橙",
        "yellow" => "黄",
        "green" => "绿",
        "cyan" => "青",
        "blue" => "蓝",
        "none" => return "已洗掉颜色，和任何颜色都相连".into(),
        other => return format!("已染色：{other}"),
    };
    format!("已染成{color}色")
}
