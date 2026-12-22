//! 压板线的自动贴齐：手里拿着一件、点在已放好的一件上时，新的那件接到线的空头上。
//!
//! 接在哪由服务端自己按 [`press_line::joint`] 重算，与单机同一条规则；客户端只报点了哪一格。

use super::block_table::{reference, BlockTable};
use super::terrain::TerrainSnapshot;
use mw_actions::Action;
use mw_factory_host::press_line;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry};

/// 把存档里的方块编号换成参考表编号来读。
struct Known<'a> {
    snapshot: &'a TerrainSnapshot,
    table: &'a BlockTable,
    reference: &'static mw_world::Registry,
}

impl BlockAccess for Known<'_> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        let id = self.snapshot.chunks.get(&pos.chunk())?.get(pos.local());
        let known = self.table.name(id).and_then(|n| self.reference.lookup(n));
        // 参考表里没有的方块不会是线上的部件，按空气看。
        Some(known.unwrap_or(mw_world::AIR))
    }
}

/// 这个动作是主手拿着部件点在线上时，新一件接在哪。`held` 是手持物的键。
pub(super) fn of_use(
    snapshot: &TerrainSnapshot,
    table: &BlockTable,
    action: &Action,
    held: &str,
) -> Option<([i32; 3], BlockId)> {
    match *action {
        Action::UseBlock { pos, hand: 0, .. } => {
            joint(snapshot, table, pos, &format!("base:{held}"))
        }
        _ => None,
    }
}

/// 手持 `held`、点在 `clicked` 时新一件的主格和转好向的方块；不是这种情况为空。
fn joint(
    snapshot: &TerrainSnapshot,
    table: &BlockTable,
    clicked: [i32; 3],
    held: &str,
) -> Option<([i32; 3], BlockId)> {
    let reference = reference().ok()?;
    let held = reference.lookup(held)?;
    let world = Known {
        snapshot,
        table,
        reference,
    };
    let clicked = BlockPos::new(clicked[0], clicked[1], clicked[2]);
    let (at, block) = press_line::joint(&world, reference, clicked, held)?;
    let block = table.id(&reference.def(block)?.name)?;
    Some(([at.x, at.y, at.z], block))
}
