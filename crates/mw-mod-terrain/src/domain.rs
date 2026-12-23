//! `Domain` 实现：放置、移除、门切换的核对与应用。

use crate::{bed, body, chunk_of, BlockPos, TerrainRead, TerrainStage, TERRAIN_ID};
use mw_runtime::{Checked, Domain, Ledger, Pin, Reject, Scope, ScopeKey};
use mw_sandbox::doors::{
    WOODEN_DOOR_LOWER_CLOSED as LC, WOODEN_DOOR_LOWER_OPEN as LO, WOODEN_DOOR_UPPER_CLOSED as UC,
    WOODEN_DOOR_UPPER_OPEN as UO,
};
use mw_world::Coord;
use mw_world::{BlockId, AIR};

/// 地形意图。`expect` 是请求里带的区块预期修订，`None` 表示不核对。
/// 床占两格，放床尾即占好床头，仍走 [`Intent::Place`]。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intent {
    /// 在 `pos` 放 `block`。放木门下半时同时放上半，放床尾时同时放床头，放整机主格时同时占好其余各格；目标格须非实心。
    Place {
        /// 位置。
        pos: BlockPos,
        /// 方块。
        block: BlockId,
        /// 预期区块修订。
        expect: Option<u64>,
    },
    /// 移除 `pos` 的方块（改成空气）。门和床的另一半、整机的其余各格一并移除。
    Remove {
        /// 位置。
        pos: BlockPos,
        /// 预期区块修订。
        expect: Option<u64>,
    },
    /// 在已有半砖上放同种半砖，叠成整格。
    Stack {
        /// 已有半砖所在的格。
        pos: BlockPos,
        /// 被点的面。
        face: u8,
        /// 手里的半砖。
        block: BlockId,
        /// 预期区块修订。
        expect: Option<u64>,
    },
    /// 切换木门开关，`lower` 是下半格，上下两半在同一个计划里。
    DoorToggle {
        /// 下半格位置。
        lower: BlockPos,
        /// 预期区块修订。
        expect: Option<u64>,
    },
}

/// 域内计划：要改写的格子，按写入顺序。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerrainPlan {
    /// `(位置, 新方块)`。
    pub sets: Vec<(BlockPos, BlockId)>,
}

/// 地形域。
pub struct TerrainDomain;

struct Doors {
    lc: BlockId,
    uc: BlockId,
    lo: BlockId,
    uo: BlockId,
}

fn doors(view: &dyn TerrainRead) -> Option<Doors> {
    Some(Doors {
        lc: view.block_id(LC)?,
        uc: view.block_id(UC)?,
        lo: view.block_id(LO)?,
        uo: view.block_id(UO)?,
    })
}

fn above(p: BlockPos) -> Result<BlockPos, Reject> {
    Ok([
        p[0],
        p[1].checked_add(1).ok_or(Reject::Invalid("坐标越界"))?,
        p[2],
    ])
}

fn below(p: BlockPos) -> Result<BlockPos, Reject> {
    Ok([
        p[0],
        p[1].checked_sub(1).ok_or(Reject::Invalid("坐标越界"))?,
        p[2],
    ])
}

fn pin_for(view: &dyn TerrainRead, chunk: [Coord; 3]) -> Result<Pin, Reject> {
    let rev = view.chunk_rev(chunk).ok_or(Reject::Missing)?;
    Ok(Pin {
        scope: Scope {
            domain: TERRAIN_ID,
            key: ScopeKey::Chunk(chunk),
        },
        rev,
    })
}

pub(crate) fn loaded(view: &dyn TerrainRead, pos: BlockPos) -> Result<BlockId, Reject> {
    view.block(pos).ok_or(Reject::Missing)
}

/// 预期修订与主目标所在区块的当前修订对比，先于其他核对，过期一律返回 `Stale`。
fn expect_rev(view: &dyn TerrainRead, pos: BlockPos, expect: Option<u64>) -> Result<(), Reject> {
    let Some(expected) = expect else {
        return Ok(());
    };
    let actual = pin_for(view, chunk_of(pos))?;
    if actual.rev != expected {
        return Err(Reject::Stale {
            scope: actual.scope,
            expected,
            actual: actual.rev,
        });
    }
    Ok(())
}

/// 汇总计划涉及的区块修订。
fn finish(
    view: &dyn TerrainRead,
    sets: Vec<(BlockPos, BlockId)>,
) -> Result<Checked<TerrainPlan>, Reject> {
    let mut chunks: Vec<[Coord; 3]> = sets.iter().map(|(p, _)| chunk_of(*p)).collect();
    chunks.sort_unstable();
    chunks.dedup();
    let pins = chunks
        .iter()
        .map(|c| pin_for(view, *c))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Checked {
        plan: TerrainPlan { sets },
        reads: pins.clone(),
        writes: pins,
        ledger: Ledger::default(),
    })
}

fn check_place(
    view: &dyn TerrainRead,
    pos: BlockPos,
    block: BlockId,
) -> Result<Vec<(BlockPos, BlockId)>, Reject> {
    if block == AIR || view.break_spec(block).is_none() {
        return Err(Reject::Invalid("放置的方块无效"));
    }
    let cur = loaded(view, pos)?;
    if cur == block {
        return Err(Reject::Invalid("目标格已是相同方块"));
    }
    let door = doors(view).is_some_and(|d| [d.lc, d.uc, d.lo, d.uo].contains(&cur));
    let occupied = view.solid(pos) || (cur != AIR && !view.liquid(pos));
    if occupied && (door || !view.replaceable(pos)) {
        return Err(Reject::Invalid("目标格已被占用"));
    }
    if view.submerged_in(block).is_some_and(|water| cur != water) {
        return Err(Reject::Invalid("只能放在水里"));
    }
    let mut sets = vec![(pos, block)];
    sets.extend(body::fills(view, pos, block)?);
    sets.extend(bed::fills(view, pos, block)?);
    if let Some(d) = doors(view) {
        if block == d.lc {
            let up = above(pos)?;
            loaded(view, up)?;
            if view.solid(up) {
                return Err(Reject::Invalid("门的上半格已被占用"));
            }
            sets.push((up, d.uc));
        } else if [d.uc, d.lo, d.uo].contains(&block) {
            return Err(Reject::Invalid("门只能从下半关闭状态放置"));
        }
    }
    Ok(sets)
}

fn check_remove(view: &dyn TerrainRead, pos: BlockPos) -> Result<Vec<(BlockPos, BlockId)>, Reject> {
    let pos = body::home(view, pos);
    let cur = loaded(view, pos)?;
    if cur == AIR {
        return Err(Reject::Missing);
    }
    let spec = view.break_spec(cur).ok_or(Reject::Invalid("方块未登记"))?;
    if !spec.breakable() {
        return Err(Reject::Invalid("方块不可破坏"));
    }
    let mut sets = vec![(pos, view.submerged_in(cur).unwrap_or(AIR))];
    sets.extend(body::clears(view, pos, cur)?);
    sets.extend(bed::clears(view, pos, cur)?);
    if let Some(d) = doors(view) {
        let partner = if cur == d.lc || cur == d.lo {
            Some((above(pos)?, if cur == d.lc { d.uc } else { d.uo }))
        } else if cur == d.uc || cur == d.uo {
            Some((below(pos)?, if cur == d.uc { d.lc } else { d.lo }))
        } else {
            None
        };
        if let Some((p, want)) = partner {
            if view.block(p) == Some(want) {
                sets.push((p, AIR));
            }
        }
    }
    Ok(sets)
}

fn check_door(view: &dyn TerrainRead, lower: BlockPos) -> Result<Vec<(BlockPos, BlockId)>, Reject> {
    let d = doors(view).ok_or(Reject::Invalid("木门方块未登记"))?;
    let low = loaded(view, lower)?;
    let up_pos = above(lower)?;
    let up = loaded(view, up_pos)?;
    let (new_low, new_up) = match (low, up) {
        (l, u) if l == d.lc && u == d.uc => (d.lo, d.uo),
        (l, u) if l == d.lo && u == d.uo => (d.lc, d.uc),
        _ => return Err(Reject::Missing),
    };
    Ok(vec![(lower, new_low), (up_pos, new_up)])
}

impl Domain for TerrainDomain {
    const ID: &'static str = TERRAIN_ID;
    type Intent = Intent;
    type Plan = TerrainPlan;
    type View = dyn TerrainRead;
    type Stage = TerrainStage;

    fn check(view: &dyn TerrainRead, intent: &Intent) -> Result<Checked<TerrainPlan>, Reject> {
        match *intent {
            Intent::Place { pos, block, expect } => {
                expect_rev(view, pos, expect)?;
                finish(view, check_place(view, pos, block)?)
            }
            Intent::Stack {
                pos,
                face,
                block,
                expect,
            } => {
                expect_rev(view, pos, expect)?;
                loaded(view, pos)?;
                let full = view
                    .stacked(pos, face, block)
                    .ok_or(Reject::Invalid("这里叠不上"))?;
                finish(view, vec![(pos, full)])
            }
            Intent::Remove { pos, expect } => {
                expect_rev(view, pos, expect)?;
                finish(view, check_remove(view, pos)?)
            }
            Intent::DoorToggle { lower, expect } => {
                expect_rev(view, lower, expect)?;
                finish(view, check_door(view, lower)?)
            }
        }
    }

    fn apply(
        view: &dyn TerrainRead,
        stage: &mut TerrainStage,
        plan: &TerrainPlan,
    ) -> Result<(), Reject> {
        // 区块须仍然加载；内容以计划为准，绝对写入后写覆盖先写。
        for (pos, _) in &plan.sets {
            loaded(view, *pos)?;
        }
        for (pos, block) in &plan.sets {
            stage.set(*pos, *block);
        }
        Ok(())
    }
}
