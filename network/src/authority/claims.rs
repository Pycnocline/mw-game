//! 服务端领地宿主：规则与存档复用 `mw_mod_claims::ClaimsHost`，这里只做接线。
//!
//! ## 与授权文件写权限的关系（双层 AND 校验）
//! - **授权文件（`AuthorityGrants`）是服主硬边界**：封禁、踢出、白名单与 `region` 规则
//!   优先；拥有领地不能绕过授权文件去读写禁止的区块。
//! - **领地域（`ClaimsServer`）是玩家领地保护层**（仅在计划含 `claims` 包时启用）：
//!   - 未圈区块：完全由授权文件决定，与旧服一致。
//!   - 已圈区块：必须**同时**满足授权文件允许写入、且领地规则允许
//!     `Action::Place`/`Action::Break`（即本队 `Tier::Member`）。
//!   - 圈地/取消圈地时同时校验授权文件对该区块列（玩家所在区块层）的写权限，
//!     避免玩家圈占授权文件禁止其编辑的区域。
//! - 存档：独占 `claims_state` 域，随权威安全边界批次一起写出，损坏时拒绝开服。

use super::srv_cmd::{ServerCommandOutcome, ServerCommandReceipt};
use super::state::AuthorityState;
use crate::web::{ClaimArea, ClaimView};
use anyhow::{anyhow, ensure, Context, Result};
use mw_mod_claims::{ClaimsHost, STATE_DOMAIN};
use mw_runtime::{PackPlan, StateStore};
use mw_session::PlayerId;
use mw_world::{BlockPos, ChunkPos, CHUNK_SIZE};

/// 清单里的领地包标识，对应 `mw_mod_claims::MANIFEST`。
const CLAIMS_PACK: &str = mw_mod_claims::MANIFEST.id;

/// 领地宿主与它独占的状态。
pub(in crate::authority) struct ClaimsServer {
    state: ClaimsHost,
    rev: u64,
}

/// 装配领地宿主。计划里没有领地包时不接线，`claims_state` 域原样保留。
pub(in crate::authority) fn open(
    plan: &PackPlan,
    store: &mut dyn StateStore,
) -> Result<Option<ClaimsServer>> {
    if !plan.contains(CLAIMS_PACK) {
        return Ok(None);
    }
    let bytes = store.read_state(STATE_DOMAIN)?;
    let state = ClaimsHost::open(bytes.as_deref()).map_err(|e| anyhow!("{STATE_DOMAIN}: {e}"))?;
    Ok(Some(ClaimsServer { state, rev: 0 }))
}

impl ClaimsServer {
    /// 写 `claims_state` 域。
    pub(in crate::authority) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        store.write_state(STATE_DOMAIN, &self.state.save())?;
        Ok(())
    }

    /// 每次状态改动加一，供网页地图只读副本按需刷新。
    pub(in crate::authority) fn revision(&self) -> u64 {
        self.rev
    }

    /// 判断玩家在指定方块坐标是否满足领地写权限（未圈区块允许）。
    pub(in crate::authority) fn can_edit(&self, player: PlayerId, pos: [i32; 3]) -> bool {
        self.state
            .can_edit(player.0, BlockPos::new(pos[0], pos[1], pos[2]))
    }

    /// `/sethome`：记主世界的个人家。
    pub(in crate::authority) fn set_home(
        &mut self,
        player: PlayerId,
        now_ms: u64,
        [x, y, z]: [i32; 3],
    ) -> Result<()> {
        let line = format!("home_set {x} {y} {z}");
        self.state
            .apply(player.0, now_ms, &line)
            .map_err(|e| anyhow!(e))?;
        self.rev += 1;
        Ok(())
    }

    pub(in crate::authority) fn home(&self, player: PlayerId) -> Option<[i32; 3]> {
        let at = self.state.snapshot().homes.get(&player.0).map(|h| h.0)?;
        Some([at.x, at.y, at.z])
    }

    /// 构造网页地图领地图层快照，按查询账户过滤本队与公开领地。
    pub(in crate::authority) fn web_claims(&self) -> ClaimView {
        let teams = self.state.memberships().into_iter().collect();
        let areas = self
            .state
            .all_claims()
            .into_iter()
            .map(|(team, public, r)| {
                (
                    team,
                    public,
                    ClaimArea {
                        x: r.x,
                        z: r.z,
                        w: r.w,
                        h: r.h,
                        name: r.name,
                    },
                )
            })
            .collect();
        ClaimView { teams, areas }
    }
}

/// 服务端解析 `/claim` 与 `/unclaim`：省略坐标时取发令玩家所在区块。
pub(super) fn parse_claim(op: &str, args: &[&str]) -> Result<super::srv_cmd::ServerCommand> {
    let line = match args {
        [] => op.to_owned(),
        [x, z] => {
            let cx: i32 = x.parse()?;
            let cz: i32 = z.parse()?;
            format!("{op} {cx} {cz}")
        }
        _ => anyhow::bail!("usage: /{op} [chunk_x chunk_z]"),
    };
    Ok(super::srv_cmd::ServerCommand::Claim(line))
}

/// 服务端解析 `/team`：支持建队、邀请、改档、移除成员与网页公开开关。
pub(super) fn parse_team(args: &[&str]) -> Result<super::srv_cmd::ServerCommand> {
    let line = match args {
        [name] => format!("team {name}"),
        ["invite", who, tier] if matches!(*tier, "guest" | "member") => {
            let id: u64 = who.parse()?;
            format!("invite {id} {tier}")
        }
        ["tier", who, tier] if matches!(*tier, "guest" | "member") => {
            let id: u64 = who.parse()?;
            format!("tier {id} {tier}")
        }
        ["remove", who] => {
            let id: u64 = who.parse()?;
            format!("remove {id}")
        }
        ["public", flag] if matches!(*flag, "on" | "off" | "true" | "false") => {
            format!("public {flag}")
        }
        _ => anyhow::bail!(
            "usage: /team <name> | invite <id> <guest|member> | tier <id> <guest|member> | remove <id> | public <on|off>"
        ),
    };
    ensure!(line.len() <= 128, "team command too long");
    Ok(super::srv_cmd::ServerCommand::Claim(line))
}

fn chunk_at(pos: [f32; 3]) -> (i32, i32, i32) {
    (
        (pos[0].floor() as i32).div_euclid(CHUNK_SIZE),
        (pos[1].floor() as i32).div_euclid(CHUNK_SIZE),
        (pos[2].floor() as i32).div_euclid(CHUNK_SIZE),
    )
}

/// 执行 `/claim`、`/unclaim` 或 `/team` 命令。
pub(super) fn run(
    st: &mut AuthorityState,
    player: PlayerId,
    line: &str,
) -> Result<ServerCommandReceipt> {
    let here = st.player_position(player);
    let now = st.world.now_ms();
    let payload = match line {
        "claim" | "unclaim" => {
            let pos = here.context("position unknown")?;
            let (cx, cy, cz) = chunk_at(pos);
            ensure!(
                st.grants.can_edit_player(player, ChunkPos::new(cx, cy, cz)),
                "chunk access denied"
            );
            format!("{line} {cx} {cz}")
        }
        other => {
            let parts: Vec<&str> = other.split_ascii_whitespace().collect();
            if let [op @ ("claim" | "unclaim"), x, z] = parts.as_slice() {
                let (cx, cz): (i32, i32) = (x.parse()?, z.parse()?);
                let cy = here.map_or(0, |p| chunk_at(p).1);
                ensure!(
                    st.grants.can_edit_player(player, ChunkPos::new(cx, cy, cz)),
                    "chunk access denied"
                );
                format!("{op} {cx} {cz}")
            } else {
                other.to_owned()
            }
        }
    };
    let c = st.claims.as_mut().context("claims are not enabled")?;
    let out = c
        .state
        .apply(player.0, now, &payload)
        .map_err(|e| anyhow!(e))?;
    c.rev += 1;
    let message = if payload.starts_with("team ") && out.len() == 4 {
        let id = u32::from_le_bytes(out.try_into().expect("team id"));
        format!("team #{id} created")
    } else {
        format!("ok: {payload}")
    };
    Ok(ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision: c.rev,
        chunk: None,
        message,
    })
}

impl AuthorityState {
    /// 领地保护层是否允许 `player` 在 `pos` 写入（未启用领地包或未圈区块时为 `true`）。
    pub(in crate::authority) fn claims_allow_edit(&self, player: PlayerId, pos: [i32; 3]) -> bool {
        self.claims.as_ref().is_none_or(|c| c.can_edit(player, pos))
    }
}

#[cfg(test)]
mod tests;
