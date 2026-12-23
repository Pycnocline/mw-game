//! 遗迹档案柜与遗迹指南针的联机一侧：世界种子只在服务端，读数和标记在这里算，用聊天栏告诉本人。
//! 挑矿床与方位的规则在 `mw-ruins`，与单机同一份。

use super::fishing::Used;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use super::CommandReceipt;
use anyhow::{anyhow, Context, Result};
use mw_actions::base::BaseViews;
use mw_actions::reach::{check_aim, Sight};
use mw_ruins::{home_archive_at, home_archive_marks, home_compass, ARCHIVE_BLOCK};
use mw_session::PlayerId;
use mw_world::{BlockId, BlockRegistry, ChunkPos, Registry, CHUNK_SIZE};
use mw_worldgen::terrain::LayeredTerrain;
use mw_worldgen::{Palette, WorldGen};

const COMPASS: &str = "ruin_compass";
/// 方位 0..8：0 正东，逆时针。
const DIRECTIONS: [&str; 8] = ["东", "东北", "北", "西北", "西", "西南", "南", "东南"];

/// 主手拿指南针，或点着档案柜时接手；其余返回 `None`。只有默认地形的主世界里有遗迹。
pub(super) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [i32; 3],
) -> Result<Option<Used>> {
    if !st.angling.has_home_ruins(&st.cur_dim) {
        return Ok(None);
    }
    let core = views.player.core(player.0).context("player missing")?;
    let holding = core
        .active()
        .held()
        .is_some_and(|s| views.player.registry().get(s.item).key == COMPASS);
    let archive = views
        .terrain
        .block(pos)
        .and_then(|b| st.block_names.get(b.0 as usize))
        .is_some_and(|n| n == ARCHIVE_BLOCK);
    let lines = if archive {
        let eye = views.eye(player.0).context("player missing")?;
        check_aim(eye, pos, Sight::Block, &|p| views.terrain.solid(p))
            .map_err(|r| anyhow!("rejected: {r:?}"))?;
        read_archive(st, views, player, pos)?
    } else if holding {
        let feet = views.eye(player.0).context("player missing")?;
        let from = [feet[0], feet[2]].map(|v| v.floor() as i64);
        vec![bearing(st.angling.dim_seed(&st.cur_dim), from)]
    } else {
        return Ok(None);
    };
    for line in lines {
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

fn bearing(seed: i64, from: [i64; 2]) -> String {
    match home_compass(seed, &LayeredTerrain::default(), from) {
        Some(b) => {
            let dir = DIRECTIONS[usize::from(b.0 % 8)];
            format!("指南针指向{dir}方的旧遗迹。")
        }
        None => "指南针没有反应，附近没有旧遗迹。".into(),
    }
}

/// 读档案柜：返回要告诉玩家的几行，并把矿床记进本人的路标。
fn read_archive(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [i32; 3],
) -> Result<Vec<String>> {
    let empty = || vec!["柜里的记录已经读不出来了。".to_owned()];
    let seed = st.angling.dim_seed(&st.cur_dim);
    let height = LayeredTerrain::default();
    let Some((ruin, kind)) = home_archive_at(seed, &height, pos.map(i64::from)) else {
        return Ok(empty());
    };
    // 生成器的方块编号以调色板为准：调色板总是最先登记。
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).map_err(anyhow::Error::msg)?;
    let marks = home_archive_marks(&WorldGen::standard(seed, palette), kind, ruin);
    if marks.is_empty() {
        return Ok(empty());
    }
    let items = views.player.registry();
    let ore = |id: BlockId| {
        let name = reg.def(id).map_or("", |d| d.name.as_str());
        mw_sandbox::mapping::drop_for_block(items, name)
            .and_then(|key| items.id(&key))
            .map_or_else(|| name.to_owned(), |i| items.get(i).name.clone())
    };
    let mut lines = vec![format!("档案里记着 {} 处矿床：", marks.len())];
    for m in marks {
        let [x, y, z] = m.pos;
        let name = ore(m.main);
        let mut line = format!("{name}矿床在 {x} {y} {z}");
        if !m.companions.is_empty() {
            let with: Vec<_> = m.companions.iter().map(|&c| ore(c)).collect();
            line.push_str(&format!("，伴生 {}", with.join(" ")));
        }
        if let Some(w) = st.waypoints.as_mut() {
            w.record_ore(
                player.0,
                st.cur_dim.as_str(),
                &format!("{name}矿床 {x} {z}"),
                m.pos,
            );
        }
        lines.push(line);
    }
    Ok(lines)
}
