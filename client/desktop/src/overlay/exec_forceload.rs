//! 单机桌面端 `/forceload` 命令执行，转调 [`VoxelGame`] 加载票接口。

use super::Overlay;
use glam::DVec3;
use mw_chat::{ForceloadOp, ForceloadRemove};
use mw_play::{TicketSource, VoxelGame, LOCAL_TICKET_OWNER};
use mw_world::{BlockPos, ChunkPos};

fn current_chunk(here: DVec3) -> ChunkPos {
    BlockPos::new(
        here.x.floor() as i32,
        here.y.floor() as i32,
        here.z.floor() as i32,
    )
    .chunk()
}

impl Overlay {
    pub(super) fn forceload_command(&mut self, op: ForceloadOp, here: DVec3, game: &mut VoxelGame) {
        match op {
            ForceloadOp::Add {
                center,
                radius_h,
                radius_v,
            } => {
                let c =
                    center.map_or_else(|| current_chunk(here), |[x, y, z]| ChunkPos::new(x, y, z));
                match game.add_load_ticket(
                    TicketSource::Command,
                    LOCAL_TICKET_OWNER,
                    c,
                    radius_h,
                    radius_v,
                    None,
                ) {
                    Ok(t) => {
                        let (used, limit) = game.load_ticket_usage();
                        self.ok(format!(
                            "已添加加载票 #{}：({}, {}, {}) rh={} rv={}（{used}/{limit} 块）",
                            t.id, t.center.x, t.center.y, t.center.z, t.radius_h, t.radius_v
                        ));
                    }
                    Err(e) => self.fail(e),
                }
            }
            ForceloadOp::Remove(target) => match target {
                ForceloadRemove::All => {
                    let removed = game.remove_all_command_tickets();
                    self.ok(format!("已移除 {} 张指令加载票", removed.len()));
                }
                ForceloadRemove::Id(id) => match game.remove_command_ticket(id) {
                    Ok(_) => self.ok(format!("已移除加载票 #{id}")),
                    Err(e) => self.fail(e),
                },
                ForceloadRemove::At([x, y, z]) => {
                    let removed = game.remove_load_tickets_at(ChunkPos::new(x, y, z));
                    self.ok(format!(
                        "已移除 {} 张位于 ({x}, {y}, {z}) 的指令加载票",
                        removed.len()
                    ));
                }
                ForceloadRemove::Here => {
                    let c = current_chunk(here);
                    let removed = game.remove_load_tickets_at(c);
                    self.ok(format!(
                        "已移除 {} 张位于 ({}, {}, {}) 的指令加载票",
                        removed.len(),
                        c.x,
                        c.y,
                        c.z
                    ));
                }
            },
            ForceloadOp::List => {
                let (used, limit) = game.load_ticket_usage();
                let list = game.list_load_tickets();
                if list.is_empty() {
                    self.ok(format!("当前无加载票（0/{limit} 块）"));
                    return;
                }
                let lines: Vec<String> = list
                    .iter()
                    .map(|t| {
                        let exp = t
                            .expires_at_ms
                            .map_or_else(|| "永久".to_owned(), |ms| format!("@{ms}ms"));
                        format!(
                            "#{} [{}] ({},{},{}) rh={} rv={} {exp}",
                            t.id,
                            t.source.as_str(),
                            t.center.x,
                            t.center.y,
                            t.center.z,
                            t.radius_h,
                            t.radius_v
                        )
                    })
                    .collect();
                self.ok(format!(
                    "加载票 {} 张（{used}/{limit} 块）：{}",
                    list.len(),
                    lines.join("；")
                ));
            }
            ForceloadOp::Query { center } => {
                let c =
                    center.map_or_else(|| current_chunk(here), |[x, y, z]| ChunkPos::new(x, y, z));
                let hits = game.query_load_tickets(c);
                if hits.is_empty() {
                    self.ok(format!("区块 ({}, {}, {}) 未被强制加载", c.x, c.y, c.z));
                } else {
                    let ids: Vec<String> = hits
                        .iter()
                        .map(|t| format!("#{}[{}]", t.id, t.source.as_str()))
                        .collect();
                    self.ok(format!(
                        "区块 ({}, {}, {}) 受加载票覆盖：{}",
                        c.x,
                        c.y,
                        c.z,
                        ids.join(", ")
                    ));
                }
            }
        }
    }
}
