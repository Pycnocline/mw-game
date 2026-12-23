//! 联机的远行舱：右键控制台起航，右键返航信标或外域里的控制台回本土。
//!
//! 搭法、燃料与维度名在 `mw_voyage`。这里只做服务端的核对与提交：扣燃料、第一次抵达时
//! 放返航信标、切维度。远外域只在区域授权模式下开（固定区块模式没有外域地形可生成）。
//! 外域里的货运控制台转给 `voyage_freight`。

use super::command::{AuthorityCommand, CommandReceipt};
use super::handoff::Ledger;
use super::service::AuthorityConfig;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::save_read::ConsistentSave;
use anyhow::{anyhow, bail, Result};
use mw_journal::Handoff;
use mw_mod_player::{Op, PlayerRead};
use mw_runtime::RawCmd;
use mw_session::{Digest, OpId, PlayerId};
use mw_voyage::capsule::{self, Ship, BEACON};
use mw_voyage::structures::CARGO_CONSOLE;
use mw_world::{BlockPos, BlockRegistry, AIR};
use mw_worldgen::dimension::{DimensionDef, DimensionId};
use mw_worldgen::versioning::GeneratorPin;

/// 找落脚点时向上看到的高度。
const SKY: i32 = 128;

/// 按区域授权开服且存档分代时，远外域与试验地块总是开着；各自要方块表里有它用到的方块。
pub(super) fn open_far(save: &mut ConsistentSave, cfg: &AuthorityConfig) {
    let generational = crate::save_read::is_generational(&cfg.save_dir).unwrap_or(false);
    if !cfg.grants.regional() || !generational {
        return;
    }
    let has = |n: &str| save.blocks.lookup(n).is_some();
    let far = far_def().filter(|_| has(mw_voyage::capsule::CONSOLE));
    let shell = mw_ruins::PLOT_SHELL.iter();
    let plot = shell
        .clone()
        .all(|n| has(&format!("base:{n}")))
        .then(mw_ruins::plot_dimension);
    for def in far.into_iter().chain(plot) {
        if save.dimensions.iter().all(|d| d.id != def.id) {
            save.dimensions.push(def);
        }
    }
}

/// 远外域的维度定义。
fn far_def() -> Option<DimensionDef> {
    Some(DimensionDef {
        id: DimensionId::parse(mw_voyage::FAR_DIMENSION).ok()?,
        pin: GeneratorPin {
            preset: mw_voyage::FAR_PRESET.into(),
            ..GeneratorPin::default()
        },
        spawn: None,
    })
}

/// 右键的是远行舱控制台或返航信标时接手；其余返回 `None`。
pub(super) fn use_block(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Result<Option<CommandReceipt>> {
    let AuthorityCommand::Use { pos, .. } = *cmd else {
        return Ok(None);
    };
    let Some(name) = name_at(st, pos) else {
        return Ok(None);
    };
    let ship = Ship::of_console(&name);
    if ship.is_none() && name != BEACON && name != CARGO_CONSOLE {
        return Ok(None);
    }
    let (player, _, now, _) = who;
    st.ensure_player(player, ticket, now)?;
    let chunk = BlockPos::new(pos[0], pos[1], pos[2]).chunk();
    st.grants
        .can_edit(ticket, chunk)
        .ok_or_else(|| anyhow!("chunk access denied"))?;
    let feet = st
        .player_position(player)
        .ok_or_else(|| anyhow!("player missing"))?;
    let reach = f64::from(mw_actions::reach::block_reach()) + 1.0;
    if (0..3).any(|k| (f64::from(pos[k]) + 0.5 - f64::from(feet[k])).abs() > reach) {
        bail!("out of reach");
    }
    if name == CARGO_CONSOLE {
        let receipt = CommandReceipt {
            chunk,
            revision: 0,
            placements: 0,
        };
        super::voyage_freight::open_port(st, who, pos, &receipt.encode())?;
        return Ok(Some(receipt));
    }
    let target = match ship {
        Some(ship) if st.cur_dim.is_main() => launch(st, who, ship, pos)?,
        _ if st.cur_dim.is_main() => bail!("已经在本土"),
        _ => DimensionId::main(),
    };
    let receipt = CommandReceipt {
        chunk,
        revision: 0,
        placements: 0,
    };
    let leave = Some(feet.map(f64::from));
    let logged = st.log_dimension(who, target.as_str(), leave, &receipt.encode())?;
    if let Err(e) = st.dims.switch(player, target.clone()) {
        st.void_logged(logged, player, who.1, who.2);
        bail!("dimension switch failed: {e}");
    }
    st.players.change_dimension(player, target.as_str(), leave);
    // 与 `/dim` 一样：位姿作废，客户端重取作用域后从落点重新入场。
    st.leave(player);
    // 区域授权按玩家位置放行区块：离场清掉了位置，先记到落点上，落点区块才读得到。
    let landing = st.players.remembered(player, target.as_str());
    let landing = landing.map(|p| p.map(|v| v as f32)).or_else(|| {
        let spawn = st.dim_spawns.get(&target)?;
        Some([0, 1, 2].map(|k| spawn[k] as f32 + if k == 1 { 1.0 } else { 0.5 }))
    });
    if let Some(feet) = landing {
        st.grants.track_position(player, feet);
        let _ = st.in_dim(&target, |st| {
            st.reconcile_residency();
        });
    }
    Ok(Some(receipt))
}

/// 核对舱和燃料、扣燃料、第一次去时放信标。返回目的维度。
fn launch(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    ship: Ship,
    console: [i32; 3],
) -> Result<DimensionId> {
    let (player, op, now, _) = who;
    let at = BlockPos::new(console[0], console[1], console[2]);
    let gaps = capsule::missing(capsule::layout(), |offset, part| {
        let cell = at.offset(offset);
        name_at(st, [cell.x, cell.y, cell.z]).as_deref() == Some(part)
    });
    if !gaps.is_empty() {
        let count: usize = gaps.iter().map(|g| g.1).sum();
        return refuse(st, player, format!("远行舱还差 {count} 个部件"));
    }
    let target = DimensionId::parse(ship.dimension).map_err(|e| anyhow!(e))?;
    if !st.dims.is_mounted(&target) {
        return refuse(st, player, "这个服务器没有开远外域".into());
    }

    let snap = st.players.snap(player, st.player_position(player));
    let core = snap
        .core(player.0)
        .ok_or_else(|| anyhow!("player missing"))?;
    let creative = core.mode == mw_mod_player::Mode::Creative;
    let have = |key: &str| {
        let id = snap.registry().id(key);
        id.map_or(0, |id| core.active().inv.count(id))
    };
    let bill = if creative {
        None
    } else {
        match capsule::pay(ship.fuel(), have("coke"), have("coal")) {
            Some(bill) => Some(bill),
            None => {
                let need = ship.fuel();
                let text = format!("燃料不够，要 {need} 份（焦炭 2 份、煤 1 份）");
                return refuse(st, player, text);
            }
        }
    };

    if st.players.remembered(player, target.as_str()).is_none() {
        st.in_dim(&target, |st| place_beacon(st, who))??;
    }

    // 记下本土的起航台：货运从它旁边的箱子里扣燃料、往里面卸货。
    let mut next = st.voyage.stations.clone();
    let home = next.entry(st.cur_dim.as_str().to_owned()).or_default();
    home.site = Some(console);
    let home = st.voyage.part(&next);
    let game = (player, op, st.world.now_ms(), who.3);
    let mut parts = vec![home];
    let mut spent = None;
    if let Some((coke, coal)) = bill {
        let ops = [("coke", coke), ("coal", coal)]
            .into_iter()
            .filter(|(_, count)| *count > 0)
            .map(|(item, count)| Op::Take {
                key: mw_runtime::ResKey {
                    item: item.into(),
                    data: Vec::new(),
                },
                count,
            })
            .collect();
        let stage = st.players.plan_all(player, ops)?;
        parts.extend(st.player_part(player, &stage));
        spent = Some(stage);
    }
    st.log_parts(Ledger::Command, game, Handoff::None, parts, &[])?;
    st.voyage.apply(next);
    if let Some(stage) = spent {
        st.players.commit_player(player, stage, now);
    }
    Ok(target)
}

/// 在当前换进的外域里找一处地面放信标，并把它记作该维度的出生点。
fn place_beacon(st: &mut AuthorityState, who: (PlayerId, OpId, u64, Digest)) -> Result<()> {
    let spawn = st.spawn.unwrap_or_default().map(|v| v as i32);
    let (x, z) = (spawn[0], spawn[2]);
    for y in (0..SKY).step_by(mw_world::CHUNK_SIZE as usize) {
        for dx in [0, 2] {
            st.ensure_resident(BlockPos::new(x + dx, y, z).chunk())?;
        }
    }
    // 落脚处和右边两格的信标都要站在实地上、头顶留空。
    let floor = |st: &AuthorityState, x: i32| {
        (1..SKY - 2).rev().find(|&y| {
            name_at(st, [x, y, z]).is_some_and(|n| n != "base:air")
                && name_at(st, [x, y + 1, z]).as_deref() == Some("base:air")
        })
    };
    let (Some(stand), Some(ground)) = (floor(st, x), floor(st, x + 2)) else {
        bail!("外域出生处找不到地面");
    };
    let cell = [x + 2, ground + 1, z];
    let chunk = BlockPos::new(cell[0], cell[1], cell[2]).chunk();
    // 只看授权规则，不看视距：玩家这时还在本土，起航台离外域出生处可以很远。
    let (player, op, now, _) = who;
    if !st.grants.owns(player, chunk) {
        bail!("chunk access denied");
    }
    let payload = format!("place {} {} {} {BEACON}", cell[0], cell[1], cell[2]).into_bytes();
    let part = st.world_part(TERRAIN_ID, (player.0, op.0), &payload);
    let game = (player, op, st.world.now_ms(), who.3);
    let logged = st.log_parts(Ledger::Command, game, Handoff::None, vec![part], &[])?;
    let expected_revision = st.world.revision(TERRAIN_ID).unwrap_or(0);
    let done = st.world.submit(RawCmd {
        target: TERRAIN_ID.into(),
        player: player.0,
        op: op.0,
        expected_revision,
        payload,
    });
    if let Err(e) = done {
        st.void_logged(logged, player, op, now);
        bail!("beacon submit failed: {e:?}");
    }
    st.mark_chunk_dirty(chunk);
    st.dim_spawns.insert(
        st.cur_dim.clone(),
        [i64::from(x), i64::from(stand), i64::from(z)],
    );
    Ok(())
}

/// 告诉玩家原因，命令按未执行处理。
pub(super) fn refuse<T>(st: &mut AuthorityState, player: PlayerId, text: String) -> Result<T> {
    st.chat.tell(player, text.clone())?;
    Err(anyhow!(text))
}

/// 当前维度里已驻留区块中某格的方块名；区块没载入时返回 `None`。
pub(super) fn name_at(st: &AuthorityState, pos: [i32; 3]) -> Option<String> {
    let cell = BlockPos::new(pos[0], pos[1], pos[2]);
    let (_, terrain) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID)?;
    let id = terrain.chunks.get(&cell.chunk())?.get(cell.local());
    if id == AIR {
        return Some("base:air".into());
    }
    st.block_names.get(id.0 as usize).cloned()
}
