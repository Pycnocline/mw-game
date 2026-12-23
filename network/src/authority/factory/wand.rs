//! 服务端的谐导棒右键：充谐、装棒头、修补、催长。算哪几格换成什么在 `mw_sandbox::wand`，与单机同一份。

use super::FactoryHost;
use crate::authority::exec_act::Planned;
use crate::authority::fishing::Used;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::CommandReceipt;
use anyhow::{anyhow, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::reach::{check_aim, Sight};
use mw_actions::Outcome;
use mw_items::Inventory;
use mw_mod_player::{Intent, Mode, Op, PlayerDomain, PlayerStage};
use mw_runtime::action::{Domain, Ledger, ResKey};
use mw_sandbox::wand::{self, Edit, Focus};
use mw_session::PlayerId;
use mw_world::{ChunkPos, CHUNK_SIZE};

/// 把一格的改动翻成玩家意图。改动只会换掉原物品、改数量或拿走一件。
fn op(views: &BaseViews<'_>, main: &Inventory, edit: Edit) -> Result<Op> {
    let reg = views.player.registry();
    let key = |s: mw_items::ItemStack| {
        let data = s.data.map(|d| (*reg.item_data(d)).clone());
        ResKey::new(
            reg.get(s.item).key.clone(),
            data.unwrap_or_default().into_iter().collect(),
        )
    };
    let old = main.get(edit.slot).context("slot is empty")?;
    let slot = u16::try_from(edit.slot).context("slot")?;
    Ok(match edit.stack {
        Some(new) if new.item != old.item || new.data != old.data => Op::SwapOne {
            slot,
            from: key(old),
            to: key(new),
        },
        rest => Op::TakeSlot {
            slot,
            key: key(old),
            count: old.count - rest.map_or(0, |s| s.count),
        },
    })
}

fn stage(views: &BaseViews<'_>, player: PlayerId, ops: Vec<Op>) -> Result<PlayerStage> {
    let mut stage = PlayerStage::default();
    for op in ops {
        let intent = Intent {
            player: player.0,
            expect_rev: None,
            op,
        };
        let checked = PlayerDomain::check(views.player, &intent).map_err(|r| anyhow!("{r:?}"))?;
        PlayerDomain::apply(views.player, &mut stage, &checked.plan)
            .map_err(|r| anyhow!("{r:?}"))?;
    }
    Ok(stage)
}

/// 手持催长棒头且存量够、点的是作物时，扣谐的那一步。
#[cfg(feature = "farm")]
pub(in crate::authority) fn grow_op(
    views: &BaseViews<'_>,
    player: PlayerId,
    block: &str,
) -> Result<Option<Op>> {
    if mw_mod_farm::host::crop_stage_of(block).is_none() {
        return Ok(None);
    }
    let core = views.player.core(player.0).context("player missing")?;
    let active = core.active();
    let reg = views.player.registry();
    wand::spend(reg, &active.inv, active.selected, Focus::Grow)
        .map(|edit| op(views, &active.inv, edit))
        .transpose()
}

/// 手持谐导棒或棒头点充谐台，或手持修补棒头的棒点方块时接手；其余返回 `None`。
pub(in crate::authority) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [i32; 3],
) -> Result<Option<Used>> {
    let core = views.player.core(player.0).context("player missing")?;
    let active = core.active();
    let reg = views.player.registry();
    let Some(held) = active.held() else {
        return Ok(None);
    };
    if !wand::is_wand_item(&reg.get(held.item).key) {
        return Ok(None);
    }
    let at_charger = views
        .terrain
        .block(pos)
        .and_then(|b| st.block_names.get(b.0 as usize))
        .is_some_and(|n| n == mw_packs::CHARGER_BLOCK);
    let main = &active.inv;
    let mut taken = None;
    let edits: Vec<Edit> = if !at_charger {
        match wand::mend(reg, main, active.selected) {
            Some(edits) => edits.to_vec(),
            None => return Ok(None),
        }
    } else if let Some(edits) = wand::install(reg, main, active.selected) {
        edits.to_vec()
    } else {
        let stock = st.factory.as_ref().and_then(|f| f.charger_stock(pos));
        match stock.and_then(|s| wand::charge(reg, main, active.selected, s)) {
            Some((edit, n)) => {
                taken = Some(n);
                vec![edit]
            }
            None => Vec::new(),
        }
    };
    let eye = views.eye(player.0).context("player missing")?;
    check_aim(eye, pos, Sight::Block, &|p| {
        p == pos || views.terrain.solid(p)
    })
    .map_err(|r| anyhow!("rejected: {r:?}"))?;
    let chunk = pos.map(|v| v.div_euclid(CHUNK_SIZE));
    let chunk = ChunkPos::new(chunk[0], chunk[1], chunk[2]);
    if edits.is_empty() {
        st.chat
            .tell(player, "台上没有能收的谐质，或没有可装棒头的棒。".into())?;
        let (revision, t) = st
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("terrain unavailable")?;
        return Ok(Some(Used::Quiet(CommandReceipt {
            chunk,
            revision,
            placements: t.placements,
        })));
    }
    // 创造模式装棒头不扣手里的棒头。
    let creative = core.mode == Mode::Creative;
    let holding_wand = wand::wand(reg, held).is_some();
    let ops = edits
        .into_iter()
        .filter(|e| !(creative && !holding_wand && e.slot == active.selected))
        .map(|e| op(views, main, e))
        .collect::<Result<Vec<_>>>()?;
    let player_stage = stage(views, player, ops)?;
    if let Some(n) = taken {
        st.factory
            .as_mut()
            .context("factory unavailable")?
            .take_charge(pos, n)
            .map_err(|e| anyhow!(e))?;
    }
    Ok(Some(Used::Commit(Box::new(Planned {
        outcome: Outcome {
            stages: BaseStages {
                player: player_stage,
                ..BaseStages::default()
            },
            ledger: Ledger::default(),
            pins: Vec::new(),
            touched: Vec::new(),
            output: Vec::new(),
            handoff: None,
        },
        chunk,
    }))))
}

impl FactoryHost {
    /// `pos` 处充谐台上的四种基谐；那里不是充谐台为 `None`。
    pub(in crate::authority) fn charger_stock(&self, pos: [i32; 3]) -> Option<[u32; 4]> {
        mw_packs::charger_stock(self.state.sites.as_ref()?.sim(), pos)
    }

    /// 从 `pos` 处的充谐台上取走这些量。
    pub(in crate::authority) fn take_charge(
        &mut self,
        pos: [i32; 3],
        taken: [u32; 4],
    ) -> Result<(), String> {
        let sites = self.state.sites.as_mut().ok_or("站点宿主未装配")?;
        let at = mw_world::BlockPos::new(pos[0], pos[1], pos[2]);
        let [a, b, c, d] = taken;
        sites
            .command(
                mw_packs::CHARGER_ID,
                "take",
                at,
                &format!("{a} {b} {c} {d}"),
            )
            .map(drop)
    }
}

#[cfg(test)]
mod tests;
