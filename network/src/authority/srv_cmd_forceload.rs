//! 服务端 `/forceload` 管理员斜杠命令解析与执行。

use super::srv_cmd::{ServerCommand, ServerCommandOutcome, ServerCommandReceipt};
use super::state::AuthorityState;
use anyhow::{bail, ensure, Result};
use mw_session::PlayerId;
use mw_world::{ChunkPos, TicketSource, MAX_TICKET_RADIUS};

/// `/forceload remove` 目标。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForceloadRemove {
    /// 按票据编号移除。
    Id(u64),
    /// 移除指定中心区块上的指令票。
    At([i32; 3]),
    /// 移除发令者当前所在区块上的指令票。
    Here,
    /// 移除全部指令票。
    All,
}

/// 服务端 `/forceload` 子命令。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForceloadCmd {
    /// 添加永久加载票（`center` 为 `None` 时取发令者当前区块）。
    Add {
        /// 目标中心区块坐标。
        center: Option<[i32; 3]>,
        /// 水平半径（区块）。
        radius_h: u8,
        /// 垂直半径（区块，默认 `1`）。
        radius_v: u8,
    },
    /// 移除加载票。
    Remove(ForceloadRemove),
    /// 列出当前维度的全部加载票。
    List,
    /// 查询覆盖指定区块的加载票。
    Query {
        /// 目标区块坐标；`None` 取发令者当前区块。
        center: Option<[i32; 3]>,
    },
}

fn parse_radius(raw: &str) -> Result<u8> {
    let r: u8 = raw.parse()?;
    ensure!(
        r <= MAX_TICKET_RADIUS,
        "radius out of range (max {MAX_TICKET_RADIUS})"
    );
    Ok(r)
}

pub(super) fn parse_forceload(args: &[&str]) -> Result<ServerCommand> {
    let cmd = match args {
        ["add"] => ForceloadCmd::Add {
            center: None,
            radius_h: 0,
            radius_v: 1,
        },
        ["add", rh] => ForceloadCmd::Add {
            center: None,
            radius_h: parse_radius(rh)?,
            radius_v: 1,
        },
        ["add", rh, rv] => ForceloadCmd::Add {
            center: None,
            radius_h: parse_radius(rh)?,
            radius_v: parse_radius(rv)?,
        },
        ["add", x, y, z] => ForceloadCmd::Add {
            center: Some([x.parse()?, y.parse()?, z.parse()?]),
            radius_h: 0,
            radius_v: 1,
        },
        ["add", x, y, z, rh] => ForceloadCmd::Add {
            center: Some([x.parse()?, y.parse()?, z.parse()?]),
            radius_h: parse_radius(rh)?,
            radius_v: 1,
        },
        ["add", x, y, z, rh, rv] => ForceloadCmd::Add {
            center: Some([x.parse()?, y.parse()?, z.parse()?]),
            radius_h: parse_radius(rh)?,
            radius_v: parse_radius(rv)?,
        },
        ["remove"] => ForceloadCmd::Remove(ForceloadRemove::Here),
        ["remove", "all"] => ForceloadCmd::Remove(ForceloadRemove::All),
        ["remove", id] => ForceloadCmd::Remove(ForceloadRemove::Id(id.parse()?)),
        ["remove", x, y, z] => {
            ForceloadCmd::Remove(ForceloadRemove::At([x.parse()?, y.parse()?, z.parse()?]))
        }
        ["list"] => ForceloadCmd::List,
        ["query"] => ForceloadCmd::Query { center: None },
        ["query", x, y, z] => ForceloadCmd::Query {
            center: Some([x.parse()?, y.parse()?, z.parse()?]),
        },
        _ => bail!(
            "usage: /forceload <add [cx cy cz] [rh] [rv]|remove [all|id|cx cy cz]|list|query [cx cy cz]>"
        ),
    };
    Ok(ServerCommand::Forceload(cmd))
}

fn player_chunk(st: &AuthorityState, player: PlayerId) -> Result<ChunkPos> {
    let feet = st
        .player_position(player)
        .ok_or_else(|| anyhow::anyhow!("player position unavailable; pass chunk coordinates"))?;
    Ok(ChunkPos::new(
        (feet[0].floor() as i32).div_euclid(mw_world::CHUNK_SIZE),
        (feet[1].floor() as i32).div_euclid(mw_world::CHUNK_SIZE),
        (feet[2].floor() as i32).div_euclid(mw_world::CHUNK_SIZE),
    ))
}

pub(super) fn execute_forceload(
    st: &mut AuthorityState,
    player: PlayerId,
    cmd: &ForceloadCmd,
) -> Result<ServerCommandReceipt> {
    let now = st.world.now_ms();
    let _ = st.load_tickets.expire(now);
    let mut target_chunk = None;
    let message = match *cmd {
        ForceloadCmd::Add {
            center,
            radius_h,
            radius_v,
        } => {
            let c = match center {
                Some([x, y, z]) => ChunkPos::new(x, y, z),
                None => player_chunk(st, player)?,
            };
            target_chunk = Some(c);
            let t = st.load_tickets.add(
                TicketSource::Command,
                player.0,
                c,
                radius_h,
                radius_v,
                None,
                now,
            )?;
            let mut mount_note = String::new();
            if st.has_chunk_loader() {
                let chunks = t.try_chunks()?;
                let loaded = match st.ensure_resident_many(&chunks, |_, _| {}) {
                    Ok(n) => n,
                    Err(e) => {
                        st.load_tickets.remove(t.id);
                        return Err(e);
                    }
                };
                if loaded < chunks.len() {
                    mount_note = format!(" [mounted {loaded}/{}]", chunks.len());
                }
            }
            let used = st.load_tickets.world_chunk_count();
            let limit = st.load_tickets.world_limit();
            format!(
                "added ticket #{} at ({},{},{}) rh={} rv={} ({used}/{limit}){mount_note}",
                t.id, c.x, c.y, c.z, radius_h, radius_v
            )
        }
        ForceloadCmd::Remove(target) => match target {
            ForceloadRemove::All => {
                let n = st.load_tickets.remove_all_command().len();
                format!("removed {n} command ticket(s)")
            }
            ForceloadRemove::Id(id) => {
                let Some(t) = st.load_tickets.get(id) else {
                    bail!("ticket #{id} not found");
                };
                ensure!(
                    t.source == TicketSource::Command,
                    "ticket #{id} has source {} and cannot be removed by /forceload",
                    t.source.as_str()
                );
                st.load_tickets.remove(id);
                format!("removed ticket #{id}")
            }
            ForceloadRemove::At([x, y, z]) => {
                let c = ChunkPos::new(x, y, z);
                let n = st.load_tickets.remove_command_at(c).len();
                format!("removed {n} command ticket(s) at ({x},{y},{z})")
            }
            ForceloadRemove::Here => {
                let c = player_chunk(st, player)?;
                let n = st.load_tickets.remove_command_at(c).len();
                format!("removed {n} command ticket(s) at ({},{},{})", c.x, c.y, c.z)
            }
        },
        ForceloadCmd::List => format_list(st),
        ForceloadCmd::Query { center } => {
            let c = match center {
                Some([x, y, z]) => ChunkPos::new(x, y, z),
                None => player_chunk(st, player)?,
            };
            target_chunk = Some(c);
            let (hits, legacy_spawn) = st.load_tickets.query(c);
            if hits.is_empty() && !legacy_spawn {
                format!("chunk ({},{},{}) not forced", c.x, c.y, c.z)
            } else {
                let mut parts: Vec<String> = hits
                    .iter()
                    .map(|t| format!("#{}[{}]", t.id, t.source.as_str()))
                    .collect();
                if legacy_spawn {
                    parts.push("spawn".to_owned());
                }
                format!(
                    "chunk ({},{},{}) forced by {}",
                    c.x,
                    c.y,
                    c.z,
                    parts.join(",")
                )
            }
        }
    };
    st.reconcile_residency();
    Ok(ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision: st.load_tickets.rev().max(1),
        chunk: target_chunk,
        message: truncate_utf8(&message, 480),
    })
}

fn format_list(st: &AuthorityState) -> String {
    let used = st.load_tickets.world_chunk_count();
    let limit = st.load_tickets.world_limit();
    let list = st.load_tickets.list();
    if list.is_empty() {
        return format!("tickets: 0 ({used}/{limit})");
    }
    let mut out = format!("tickets: {} ({used}/{limit}): ", list.len());
    for (i, t) in list.iter().enumerate() {
        let entry = format!(
            "#{}[{}] ({},{},{}) r={}/{}; ",
            t.id,
            t.source.as_str(),
            t.center.x,
            t.center.y,
            t.center.z,
            t.radius_h,
            t.radius_v
        );
        if out.len() + entry.len() > 450 {
            out.push_str(&format!("+{} more", list.len() - i));
            break;
        }
        out.push_str(&entry);
    }
    out
}

fn truncate_utf8(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_owned();
    }
    let mut end = max_bytes;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_owned()
}
