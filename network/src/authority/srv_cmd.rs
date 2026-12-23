//! 实时权威服务端斜杠命令通道（`MWX1`）的解析、权限映射、回执编解码与受控状态。

use super::grants::CommandPerm;
use super::policy::BlastAccess;
use super::srv_cmd_admin::{
    parse_ban, parse_explosives, parse_kick, parse_unban, parse_whitelist, WhitelistOp,
};
use super::srv_cmd_parse::{
    parse_dim, parse_dock, parse_give, parse_kill, parse_setblock, parse_time, parse_tp,
    parse_waypoint, parse_weather,
};
use anyhow::{bail, ensure, Context, Result};
use mw_session::PlayerId;
use mw_world::ChunkPos;

pub(crate) const SERVER_CMD_REQUEST: &[u8; 4] = b"MWX1";
const RECEIPT_MAGIC: &[u8; 4] = b"MSR1";

/// 单条服务端命令行允许的最大 UTF-8 字节长度。
pub const MAX_SERVER_CMD_LEN: usize = 4096;
/// 单条回执消息允许的最大 UTF-8 字节长度。
const MAX_RECEIPT_MSG_LEN: usize = 512;

/// `/time` 命令的子操作。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ServerTimeOp {
    /// 设置为 0..24 小时制时间。
    Set(f32),
    /// 向后拨动若干小时。
    Add(f32),
    /// 查询当前服务端时间与冻结状态。
    Query,
    /// 冻结或恢复时间流逝。
    Freeze(bool),
}

/// 服务端已解析的斜杠命令。
#[derive(Clone, Debug, PartialEq)]
pub enum ServerCommand {
    /// 在指定世界方块坐标放置或替换方块。
    SetBlock {
        /// 目标世界坐标 `[x, y, z]`。
        pos: [i32; 3],
        /// 稳定方块名（如 `"base:stone"`）。
        block: String,
    },
    /// 请求发放物品（当前记录受控待交接结果，待玩家分片库存上线后落袋）。
    Give {
        /// 稳定物品名。
        item: String,
        /// 数量（`1..=4096`）。
        count: u32,
    },
    /// 传送至绝对世界坐标（更新服务端权威位置状态）。
    Tp {
        /// 目标世界坐标 `[x, y, z]`。
        pos: [f64; 3],
    },
    /// 查询或修改服务端时间状态。
    Time(ServerTimeOp),
    /// 设置服务端天气标识。
    Weather(String),
    /// 把发令玩家切到另一个已挂载的维度，背包与坐标随身。
    Dim {
        /// 目标维度标识，如 `base:overworld`。
        dim: String,
    },
    /// 管理员踢出在线玩家。
    Kick {
        /// 目标已验玩家编号。
        target: PlayerId,
        /// 可选踢出原因。
        reason: String,
    },
    /// 管理员封禁玩家（立即踢出并拒绝后续请求与重连）。
    Ban {
        /// 目标已验玩家编号。
        target: PlayerId,
        /// 可选封禁原因。
        reason: String,
    },
    /// 管理员解除玩家封禁。
    Unban {
        /// 目标已验玩家编号。
        target: PlayerId,
    },
    /// 管理员管理白名单开关与成员。
    Whitelist(WhitelistOp),
    /// 管理员设置谁能摆放和点燃炸药。
    Explosives(BlastAccess),
    /// 让发令玩家自己立即死亡：体征域判死，生存模式在同一次提交里放遗物箱并搬走背包。
    /// 同一操作号重试得到原回执，不再执行。需要 `give` 级权限。
    Kill,
    /// 个人路标命令，参数原样交给路标域（子命令在解析时核对）。只改发令玩家自己的路标。
    Waypoint(String),
    /// 列出巨构停靠点，带序号时传送过去。与个人路标同样的权限。
    Dock(Option<u32>),
    /// 领地与队伍命令（`/claim`、`/unclaim`、`/team`），规范化后交给领地域。
    Claim(String),
    /// 为发令玩家生成网页控制台配对码，回执消息里带码。需要 `web` 权限。
    WebPair,
    /// 创造、调试与回家指令，语法在 `mw-cheats`。
    Cheat(mw_cheats::Cheat),
    /// 传送到发令玩家自己的路标。
    TpWaypoint(String),
    /// 执行受权限保护的体素区域雕刻命令（`//<subcmd>`、`/edit <subcmd>` 或 `/sculpt <subcmd>`）。
    Sculpt {
        /// 规范化后的子命令参数。
        args: Vec<String>,
    },
    /// 管理员强制加载票命令（`/forceload add|remove|list|query`）。
    Forceload(super::srv_cmd_forceload::ForceloadCmd),
}

impl ServerCommand {
    /// 解析一条斜杠命令文本（允许省略前导 `/`），拒绝未知命令与越界参数。
    pub fn parse(line: &str) -> Result<Self> {
        ensure!(
            !line.is_empty() && line.len() <= MAX_SERVER_CMD_LEN,
            "command length out of range"
        );
        let body = line.trim();
        if let Some(rest) = body.strip_prefix("//") {
            let args = rest.split_ascii_whitespace().map(str::to_owned).collect();
            return Ok(Self::Sculpt { args });
        }
        let body = body.strip_prefix('/').unwrap_or(body);
        ensure!(!body.is_empty(), "empty command");
        let parts: Vec<&str> = body.split_ascii_whitespace().collect();
        let name = parts[0].to_ascii_lowercase();
        if let Some(cheat) = mw_cheats::Cheat::parse(&name, &parts[1..]) {
            let cheat = cheat.with_context(|| format!("bad arguments for /{name}"))?;
            return Ok(Self::Cheat(cheat));
        }
        match name.as_str() {
            "setblock" => parse_setblock(&parts[1..]),
            "give" => parse_give(&parts[1..]),
            "tp" => match parts[1..] {
                [mark] => Ok(Self::TpWaypoint(mark.to_owned())),
                _ => parse_tp(&parts[1..]),
            },
            "time" => parse_time(&parts[1..]),
            "weather" => parse_weather(&parts[1..]),
            "dim" => parse_dim(&parts[1..]),
            "kick" => parse_kick(&parts[1..]),
            "ban" => parse_ban(&parts[1..]),
            "unban" => parse_unban(&parts[1..]),
            "whitelist" => parse_whitelist(&parts[1..]),
            "explosives" => parse_explosives(&parts[1..]),
            "kill" => parse_kill(&parts[1..]),
            "waypoint" => parse_waypoint(&parts[1..]),
            "dock" => parse_dock(&parts[1..]),
            "claim" | "unclaim" => super::claims::parse_claim(parts[0], &parts[1..]),
            "team" => super::claims::parse_team(&parts[1..]),
            "webpair" => {
                ensure!(parts.len() == 1, "usage: /webpair");
                Ok(Self::WebPair)
            }
            "edit" | "sculpt" => Ok(Self::Sculpt {
                args: parts[1..].iter().map(|s| (*s).to_owned()).collect(),
            }),
            "forceload" => super::srv_cmd_forceload::parse_forceload(&parts[1..]),
            other => bail!("unknown server command: {other}"),
        }
    }

    /// 返回执行该命令所需的最小权限项。
    pub fn required_perm(&self) -> CommandPerm {
        match self {
            Self::SetBlock { .. } => CommandPerm::SetBlock,
            Self::Give { .. } | Self::Kill => CommandPerm::Give,
            Self::Tp { .. } | Self::TpWaypoint(_) => CommandPerm::Tp,
            Self::Cheat(c) if c.privileged() => CommandPerm::Creative,
            Self::Cheat(_) => CommandPerm::Player,
            Self::Waypoint(_) | Self::Dock(_) => CommandPerm::Waypoint,
            Self::Claim(_) => CommandPerm::Claim,
            Self::Time(_) => CommandPerm::Time,
            Self::Weather(_) => CommandPerm::Weather,
            Self::Dim { .. } => CommandPerm::Dim,
            Self::WebPair => CommandPerm::Web,
            Self::Sculpt { .. } => CommandPerm::Sculpt,
            Self::Kick { .. }
            | Self::Ban { .. }
            | Self::Unban { .. }
            | Self::Whitelist(_)
            | Self::Explosives(_) => CommandPerm::Admin,
            Self::Forceload(_) => CommandPerm::Forceload,
        }
    }

    /// 若命令作用在具体区块（如 `/setblock`），返回对应区块坐标供写权限二次校验。
    pub fn target_chunk(&self) -> Option<ChunkPos> {
        match self {
            Self::SetBlock { pos, .. } => Some(ChunkPos::new(
                pos[0].div_euclid(mw_world::CHUNK_SIZE),
                pos[1].div_euclid(mw_world::CHUNK_SIZE),
                pos[2].div_euclid(mw_world::CHUNK_SIZE),
            )),
            _ => None,
        }
    }
}

/// 服务端命令执行结果类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ServerCommandOutcome {
    /// 已在服务端权威状态生效。
    Applied = 0,
    /// 已通过权限与参数校验，处于受控待交接状态（例如物品库存尚未上线）。
    Deferred = 1,
}

impl ServerCommandOutcome {
    fn from_byte(b: u8) -> Result<Self> {
        match b {
            0 => Ok(Self::Applied),
            1 => Ok(Self::Deferred),
            other => bail!("unknown server command outcome {other}"),
        }
    }
}

/// 服务端执行斜杠命令后返回的幂等回执。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerCommandReceipt {
    /// 业务结果类别。
    pub outcome: ServerCommandOutcome,
    /// 命令完成时的相关修订号或序号。
    pub revision: u64,
    /// 若改动了区块，携带目标区块坐标便于客户端刷新。
    pub chunk: Option<ChunkPos>,
    /// 面向玩家或日志的简明结果说明。
    pub message: String,
}

impl ServerCommandReceipt {
    /// 编码为带 `MSR1` 魔数的规范小端字节序列。
    pub fn encode(&self) -> Result<Vec<u8>> {
        let msg = self.message.as_bytes();
        ensure!(msg.len() <= MAX_RECEIPT_MSG_LEN, "receipt message too long");
        let mut out = Vec::with_capacity(4 + 1 + 8 + 1 + 12 + 4 + msg.len());
        out.extend_from_slice(RECEIPT_MAGIC);
        out.push(self.outcome as u8);
        out.extend_from_slice(&self.revision.to_le_bytes());
        match self.chunk {
            Some(c) => {
                out.push(1);
                out.extend_from_slice(&c.x.to_le_bytes());
                out.extend_from_slice(&c.y.to_le_bytes());
                out.extend_from_slice(&c.z.to_le_bytes());
            }
            None => out.push(0),
        }
        out.extend_from_slice(&(msg.len() as u32).to_le_bytes());
        out.extend_from_slice(msg);
        Ok(out)
    }

    /// 从规范小端字节序列解码回执并拒绝尾部多余字节。
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() >= 18, "truncated server command receipt");
        ensure!(&bytes[0..4] == RECEIPT_MAGIC, "bad server receipt magic");
        let outcome = ServerCommandOutcome::from_byte(bytes[4])?;
        let revision = u64::from_le_bytes(bytes[5..13].try_into()?);
        let (chunk, offset) = match bytes[13] {
            0 => (None, 14usize),
            1 => {
                ensure!(bytes.len() >= 30, "truncated server receipt chunk");
                let c = ChunkPos::new(
                    i32::from_le_bytes(bytes[14..18].try_into()?),
                    i32::from_le_bytes(bytes[18..22].try_into()?),
                    i32::from_le_bytes(bytes[22..26].try_into()?),
                );
                (Some(c), 26usize)
            }
            other => bail!("invalid server receipt chunk flag {other}"),
        };
        let len = u32::from_le_bytes(bytes[offset..offset + 4].try_into()?) as usize;
        ensure!(len <= MAX_RECEIPT_MSG_LEN, "receipt message too large");
        let start = offset + 4;
        let end = start.checked_add(len).context("receipt length overflow")?;
        ensure!(bytes.len() == end, "invalid server receipt length");
        let message = std::str::from_utf8(&bytes[start..end])
            .context("invalid receipt utf8")?
            .to_owned();
        Ok(Self {
            outcome,
            revision,
            chunk,
            message,
        })
    }
}
