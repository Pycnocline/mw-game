//! 在大环上挖放：占好几格的整机一次放下、一次拆走，能运转的机器和电力设备也收。

use super::decks::{carries, editable_in, ensure_placeable, near_in};
use super::exec_blocks::inside;
use super::state::AuthorityState;
use anyhow::{ensure, Context, Result};
use mw_space_store::SpaceKey;
use mw_world::{can_stand, BlockId, BlockPos, BlockRegistry, Body};

/// 一次挖放要写的各格。
pub(super) type Sets = [([i32; 3], BlockId)];

fn at([x, y, z]: [i32; 3]) -> BlockPos {
    BlockPos::new(x, y, z)
}

/// 这几格能不能改；`put` 为真时还要放得下。
pub(super) fn check(st: &mut AuthorityState, key: SpaceKey, sets: &Sets, put: bool) -> Result<()> {
    let space = st.decks.ring(key).context("没有这座环")?.1;
    let free = sets.iter().all(|(p, _)| editable_in(space, at(*p)));
    ensure!(free, "环的边缘和骨架不能改");
    if put {
        check_put(st, key, sets)?;
    }
    Ok(())
}

/// 不收要看邻格的管线，不能压着人，下面要站得住。
fn check_put(st: &mut AuthorityState, key: SpaceKey, sets: &Sets) -> Result<()> {
    let blocks = st.deck_blocks()?;
    let rides = st.rides_on_ring()?;
    let (_, space) = st.decks.ring(key).context("没有这座环")?;
    let fill = |b| matches!(blocks.body(b), Some(Body::Fill(_)));
    for &(pos, block) in sets {
        ensure_placeable(space, at(pos))?;
        // 占位格跟着主格走，不单独核对。
        if !fill(block) {
            let cargo = st.block_table.spec(block).is_some_and(|s| carries(&s));
            let runs = rides.get(block.0 as usize) == Some(&true);
            let fits = cargo || runs || st.block_table.ring_takes(block);
            ensure!(fits, "这种方块还不能放在环上");
            ensure!(can_stand(space, &*blocks, at(pos), block), "这里放不稳");
        }
        let crowded = st.riders(key.0).into_iter().any(|(who, feet)| {
            let near = near_in(space, pos, feet);
            inside(&[(who, feet)], at(near)) > 0
        });
        ensure!(!blocks.is_solid(block) || !crowded, "有人站在这里");
    }
    Ok(())
}

/// 写进环里。调用前先用 [`check`] 核对过。
pub(super) fn change(st: &mut AuthorityState, key: SpaceKey, sets: &Sets) -> Result<()> {
    let blocks = st.deck_blocks()?;
    for &(pos, block) in sets {
        st.decks.set_on_ring(key, at(pos), block, &*blocks)?;
    }
    Ok(())
}
