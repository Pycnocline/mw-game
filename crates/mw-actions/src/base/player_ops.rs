//! 玩家域的多步计划：顺序试放、核对容量，并按操作改记账本。

use crate::base::{BasePlans, BaseViews};
use crate::table::PLAYER;
use crate::Part;
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerStage};
use mw_runtime::action::{Domain, Ledger, Place, Reason, Reject};

/// 玩家域账本行的改记方式。
#[derive(Clone, Copy)]
pub(crate) enum Book {
    /// 原样保留（放置扣料 `Consume`、工具磨损 `ToolWear`）。
    Keep,
    /// 方块掉落：`Give` 的 `Mint(Spawn)` 改记为 `Mint(BlockDrop)`。
    BlockDrop,
    /// 搬运：去掉铸造与销毁行，由容器或地面一侧的行对冲。
    Transfer,
}

fn rewrite(ledger: Ledger, book: Book) -> Ledger {
    let rows = ledger
        .0
        .into_iter()
        .filter_map(|(key, place, delta)| match (book, place) {
            (Book::BlockDrop, Place::Mint(Reason::Spawn)) => {
                Some((key, Place::Mint(Reason::BlockDrop), delta))
            }
            (Book::Transfer, Place::Mint(_) | Place::Burn(_)) => None,
            _ => Some((key, place, delta)),
        });
    Ledger(rows.collect())
}

/// 依次核对并在暂存差量上试放每一步，任何一步放不下整条拒绝。
/// 计划写入 `plans.player`，返回玩家域的核对摘要。
pub(crate) fn player_part(
    views: &BaseViews<'_>,
    player: u64,
    ops: Vec<(Op, Book)>,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let mut scratch = PlayerStage::default();
    let mut part = Part {
        domain: PLAYER,
        reads: Vec::new(),
        writes: Vec::new(),
        ledger: Ledger::default(),
    };
    let mut list = Vec::with_capacity(ops.len());
    for (op, book) in ops {
        let intent = Intent {
            player,
            expect_rev: None,
            op,
        };
        let checked = PlayerDomain::check(views.player, &intent)?;
        PlayerDomain::apply(views.player, &mut scratch, &checked.plan)?;
        if part.reads.is_empty() {
            part.reads = checked.reads;
            part.writes = checked.writes;
        }
        part.ledger.append(rewrite(checked.ledger, book));
        list.push(checked.plan);
    }
    plans.player = Some(list);
    Ok(part)
}
