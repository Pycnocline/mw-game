//! 联机区域建造器：手持右键的裁决。用什么型号、放什么方块、背包和电池全取服务端记录，客户端只给选区与是否潜行。
//! 账本规则与单机同一份（`mw_packs::area`）。地形、背包和撤销记录写在同一条交接日志里；
//! 成不成都发一条只有本人看得到的话，被拒的命令封存为未执行。

use super::command::{chunk_of_block, AuthorityCommand, CommandReceipt};
use super::command_codec::{put_pos, read_pos};
use super::handoff::Ledger;
use super::handoff_hook::Part;
use super::state::{qualify, split_qualified, AuthorityState};
use super::terrain::bulk::{encode, group, HOST_WRITER};
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, ensure, Context, Result};
use mw_journal::Handoff;
use mw_mod_player::{Mode, PlayerRead};
use mw_packs::area::{builder_tier, AreaJob, AreaReport, AreaStop, AreaTool};
use mw_runtime::{RawCmd, Reader, StateStore, Writer};
use mw_session::{Digest, OpId, PlayerId};
use std::collections::BTreeMap;

mod site;
use site::{refusal, Site};

/// 日志域名（可带 `@维度`），也是账本的存档域名。
pub(super) const DOMAIN: &str = "authority-area";
/// 命令编号，见 `command_codec`。
const TAG: u8 = 27;
/// 选区的角离人最远多少格（待平衡）。
const REACH: f64 = 96.0;
/// 一次最多圈多少格，免得一条日志装不下（待平衡）。
const MAX_VOLUME: u64 = 65_536;

/// 全部玩家的建造器账本：键是带维度的域名与玩家号。
#[derive(Default)]
pub(super) struct AreaLog {
    rev: u64,
    tools: BTreeMap<(String, u64), AreaTool>,
}

impl AreaLog {
    /// 读不出就拒绝开服：撤销记录和建造器里的电量都在这里。
    pub(super) fn open(store: &mut dyn StateStore) -> Result<Self> {
        let Some(bytes) = store.read_state(DOMAIN)? else {
            return Ok(Self::default());
        };
        Self::decode(&bytes).map_err(|e| anyhow!("{DOMAIN} 存档域损坏：{e}"))
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        let mut out = Self {
            rev: r.u64()?,
            tools: BTreeMap::new(),
        };
        for _ in 0..r.u32()? {
            let name = String::from_utf8(r.bytes()?.to_vec()).map_err(|e| e.to_string())?;
            let player = r.u64()?;
            let tool = AreaTool::decode(r.bytes()?)?;
            out.tools.insert((name, player), tool);
        }
        Ok(out)
    }

    pub(super) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        // 没用过建造器的世界不多写一个域。
        if self.rev == 0 {
            return Ok(());
        }
        let mut w = Writer::new();
        w.u64(self.rev).u32(self.tools.len() as u32);
        for ((name, player), tool) in &self.tools {
            w.bytes(name.as_bytes()).u64(*player).bytes(&tool.encode());
        }
        store.write_state(DOMAIN, &w.finish())?;
        Ok(())
    }
}

pub(super) fn encode_command(corners: &Option<[[i32; 3]; 2]>, sneak: bool) -> Vec<u8> {
    let mut out = vec![TAG, u8::from(sneak)];
    for pos in corners.iter().flatten() {
        put_pos(&mut out, pos);
    }
    out
}

pub(super) fn decode_command(input: &[u8]) -> Result<AuthorityCommand> {
    let (&sneak, rest) = input.split_first().context("truncated area command")?;
    ensure!(sneak <= 1, "bad area command");
    let corners = match rest.len() {
        0 => None,
        24 => Some([read_pos(&rest[..12])?, read_pos(&rest[12..])?]),
        _ => bail!("bad area command"),
    };
    Ok(AuthorityCommand::Area {
        corners,
        sneak: sneak == 1,
    })
}

pub(super) fn run_area(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    let done = apply(st, ticket, (player, op, now, digest), cmd);
    let text = match &done {
        Ok((_, text)) => text.clone(),
        Err(why) => why.to_string(),
    };
    st.chat.tell(player, text)?;
    super::exec_life::settle(st, who, now, done.map(|(receipt, _)| receipt))
}

fn said(done: AreaReport) -> String {
    let n = done.changed;
    match done.stop {
        None => format!("建造器改了 {n} 格"),
        Some(AreaStop::Stock { .. }) => format!("材料不够，改了 {n} 格就停了"),
        Some(AreaStop::Space { .. }) => format!("背包放不下，改了 {n} 格就停了"),
        Some(AreaStop::Energy) => format!("电量不够，改了 {n} 格就停了"),
    }
}

fn apply(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Result<(CommandReceipt, String)> {
    let AuthorityCommand::Area { corners, sneak } = *cmd else {
        bail!("不是建造器命令");
    };
    let (player, op, now, _) = who;
    st.ensure_player(player, ticket, now)?;
    let feet = st.player_position(player).context("还没进入世界")?;
    let snap = st.players.snap(player, Some(feet));
    let core = snap.core(player.0).context("还没进入世界")?;
    let creative = core.mode == Mode::Creative;
    let items = st.players.registry();
    let held = core.active().held();
    let tier = held
        .and_then(|h| builder_tier(&items.get(h.item).key))
        .context("手上不是区域建造器")?;
    let off = core.active().off_held().map(|o| o.item);
    let before = core.active().clone();
    let job = match (off, sneak) {
        (Some(item), false) => Some(AreaJob::Fill(item)),
        (Some(item), true) => Some(AreaJob::Replace(item)),
        (None, false) => Some(AreaJob::Clear),
        (None, true) => None,
    };
    let name = qualify(DOMAIN, &st.cur_dim);
    let key = (name.clone(), player.0);
    let mut tool = match st.area.tools.get(&key) {
        Some(tool) => tool.fork().map_err(anyhow::Error::msg)?,
        None => AreaTool::default(),
    };
    let cells = match job {
        None => tool.last_cells(),
        Some(job) => {
            let corners = corners.context("先记下两个角")?;
            site::admit(st, feet, corners, job, (player, creative))?;
            vec![corners[0], corners[1]]
        }
    };
    site::reachable(st, ticket, &cells, job.is_none())?;
    let (_, terrain) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("地形不可用")?;
    let items = st.players.registry();
    let mut inv = before.clone();
    let mut world = Site::new(st, terrain)?;
    let now_ms = st.world.now_ms();
    let (text, ran) = match job {
        None => {
            let n = tool.undo(creative, &mut world, &mut inv, items);
            let n = n.map_err(anyhow::Error::msg)?;
            (format!("撤销了 {n} 格"), None)
        }
        Some(job) => {
            let corners = corners.context("先记下两个角")?;
            let done = tool.run(
                tier, job, corners, now_ms, creative, &mut world, &mut inv, items,
            );
            let done = done.map_err(refusal)?;
            ensure!(done.changed > 0, "{}", said(done));
            (said(done), Some(tier))
        }
    };
    let sets: Vec<_> = world.writes.into_iter().collect();
    for (pos, _) in &sets {
        ensure!(
            st.grants.can_edit(ticket, chunk_of_block(pos)).is_some(),
            "有一部分不归你编辑"
        );
    }
    let ops = site::inventory_ops(items, &before, &inv);
    let stage = st.players.plan_all(player, ops)?;
    let edits = group(&sets);
    let expected_revision = st.world.revision(TERRAIN_ID).unwrap_or(0);
    let receipt = CommandReceipt {
        chunk: cmd.chunk_pos(),
        revision: expected_revision + 1,
        placements: terrain.placements + sets.len() as u64,
    };
    let writer_op = expected_revision + 1;
    let payload = encode(&edits);
    let mut parts = vec![st.world_part(TERRAIN_ID, (HOST_WRITER, writer_op), &payload)];
    parts.extend(st.player_part(player, &stage));
    let rev = st.area.rev;
    let mut delta = player.0.to_le_bytes().to_vec();
    delta.extend(tool.delta(ran));
    parts.push(Part {
        name,
        pre: rev,
        post: rev + 1,
        stage: delta,
    });
    let logged = st.log_parts(
        Ledger::Command,
        who,
        Handoff::None,
        parts,
        &receipt.encode(),
    )?;
    let sent = st.world.submit(RawCmd {
        target: TERRAIN_ID.into(),
        player: HOST_WRITER,
        op: writer_op,
        expected_revision,
        payload,
    });
    if let Err(e) = sent {
        st.void_logged(logged, player, op, now);
        bail!("submit failed: {e:?}");
    }
    let at = st.world.now_ms();
    st.players.commit_player(player, stage, at);
    st.area.tools.insert(key, tool);
    st.area.rev = rev + 1;
    for &pos in edits.keys() {
        st.mark_chunk_dirty(pos);
    }
    Ok((receipt, text))
}

/// 重放用：账本域的当前修订。
pub(super) fn current_rev(st: &AuthorityState) -> u64 {
    st.area.rev
}

/// 重放用：把日志里的那一步做到账本上。
pub(super) fn redo(st: &mut AuthorityState, name: &str, stage: &[u8], post: u64) -> Result<()> {
    split_qualified(name)?;
    ensure!(st.area.rev + 1 == post, "area builder replay");
    let (player, delta) = stage.split_first_chunk::<8>().context("area stage")?;
    let key = (name.to_owned(), u64::from_le_bytes(*player));
    let now = st.world.now_ms();
    let tool = st.area.tools.entry(key).or_default();
    tool.redo(delta, now).map_err(anyhow::Error::msg)?;
    st.area.rev = post;
    Ok(())
}
