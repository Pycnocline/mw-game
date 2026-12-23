//! 服务端斜杠命令的参数解析与轻量权威世界状态。

use super::srv_cmd::{ServerCommand, ServerTimeOp};
use anyhow::{bail, ensure, Result};

/// 单次 `/give` 允许的最大数量。
const MAX_GIVE_COUNT: u32 = 4096;
/// `/tp` 允许的垂直绝对坐标上限。
const MAX_TP_Y: f64 = 100_000.0;
/// 传送与管理命令修订。玩家位置和环境只保存在对应权威模块中。
#[derive(Default)]
pub(super) struct ServerWorldState {
    pub(super) teleport_revision: u64,
    /// 踢出、封禁和白名单命令回执的修订号。
    pub(super) admin_revision: u64,
    /// 网页控制台的权威线程一侧；没开网页控制台时为空。
    pub(super) web: Option<crate::web::Feed>,
    /// 网页指令的操作号计数，只用来区分日志记录。
    pub(super) web_ops: u64,
    /// 重放日志收集到的网页回执，接上网关时交还。
    pub(super) web_done: Vec<(u64, crate::web::WebReceipt)>,
}

pub(super) fn parse_setblock(args: &[&str]) -> Result<ServerCommand> {
    let &[xs, ys, zs, block] = args else {
        bail!("usage: /setblock <x> <y> <z> <block>");
    };
    let pos: [i32; 3] = [xs.parse()?, ys.parse()?, zs.parse()?];
    ensure!(
        mw_world::in_horizontal_bounds(i64::from(pos[0]), i64::from(pos[2])),
        "setblock coordinates out of range (max ±{})",
        mw_world::HORIZONTAL_LIMIT
    );
    ensure!(is_valid_id(block), "invalid block id");
    Ok(ServerCommand::SetBlock {
        pos,
        block: block.to_owned(),
    })
}

pub(super) fn parse_give(args: &[&str]) -> Result<ServerCommand> {
    let (item, count) = match *args {
        [item] => (item, 1u32),
        [item, n] => (item, n.parse()?),
        _ => bail!("usage: /give <item> [count]"),
    };
    ensure!(is_valid_id(item), "invalid item id");
    ensure!(
        (1..=MAX_GIVE_COUNT).contains(&count),
        "give count out of range"
    );
    Ok(ServerCommand::Give {
        item: item.to_owned(),
        count,
    })
}

fn parse_finite_f64(raw: &str) -> Result<f64> {
    let v = raw
        .parse::<f64>()
        .map_err(|_| anyhow::anyhow!("invalid coordinate: {raw}"))?;
    ensure!(v.is_finite(), "teleport coordinates must be finite");
    Ok(v)
}

pub(super) fn parse_tp(args: &[&str]) -> Result<ServerCommand> {
    let &[xs, ys, zs] = args else {
        bail!("usage: /tp <x> <y> <z>");
    };
    let pos = [
        parse_finite_f64(xs)?,
        parse_finite_f64(ys)?,
        parse_finite_f64(zs)?,
    ];
    let limit_f32 = mw_world::HORIZONTAL_LIMIT_F32 as f64;
    ensure!(
        mw_world::in_horizontal_bounds_f64(pos[0], pos[2])
            && pos[0].abs() <= limit_f32
            && pos[2].abs() <= limit_f32
            && pos[1].abs() <= MAX_TP_Y,
        "teleport coordinates out of range (max ±{})",
        mw_world::HORIZONTAL_LIMIT
    );
    Ok(ServerCommand::Tp { pos })
}

pub(super) fn parse_time(args: &[&str]) -> Result<ServerCommand> {
    let op = match *args {
        ["query"] => ServerTimeOp::Query,
        ["stop"] => ServerTimeOp::Freeze(true),
        ["start"] => ServerTimeOp::Freeze(false),
        ["set", raw] => {
            let h = match raw.to_ascii_lowercase().as_str() {
                "sunrise" => 6.0,
                "day" => 8.0,
                "noon" => 12.0,
                "sunset" => 18.0,
                "night" => 20.0,
                "midnight" => 0.0,
                _ => raw.parse::<f32>()?,
            };
            ensure!(h.is_finite() && (0.0..24.0).contains(&h), "invalid time");
            ServerTimeOp::Set(h)
        }
        ["add", raw] => {
            let delta = raw.parse::<f32>()?;
            ensure!(delta.is_finite() && delta.abs() <= 240.0, "invalid time");
            ServerTimeOp::Add(delta)
        }
        ["freeze", raw] => match raw.to_ascii_lowercase().as_str() {
            "on" | "true" | "stop" => ServerTimeOp::Freeze(true),
            "off" | "false" | "start" => ServerTimeOp::Freeze(false),
            _ => bail!("usage: /time freeze <on|off>"),
        },
        _ => bail!("usage: /time <set|add|query|freeze> ..."),
    };
    Ok(ServerCommand::Time(op))
}

pub(super) fn parse_weather(args: &[&str]) -> Result<ServerCommand> {
    let &[id] = args else {
        bail!("usage: /weather <id>");
    };
    ensure!(is_valid_id(id), "invalid weather id");
    Ok(ServerCommand::Weather(id.to_owned()))
}

pub(super) fn is_valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b':' | b'_' | b'-' | b'.' | b'/'))
}

pub(super) fn parse_dim(args: &[&str]) -> Result<ServerCommand> {
    let &[id] = args else {
        bail!("usage: /dim <dimension>");
    };
    // 与单机一样：不带命名空间的名字算 `base:` 下的。
    let dim = match id.contains(':') {
        true => id.to_owned(),
        false => format!("base:{id}"),
    };
    crate::dimension::DimensionId::parse(&dim).map_err(|e| anyhow::anyhow!(e))?;
    Ok(ServerCommand::Dim { dim })
}

pub(super) fn parse_kill(args: &[&str]) -> Result<ServerCommand> {
    ensure!(args.is_empty(), "usage: /kill");
    Ok(ServerCommand::Kill)
}

pub(super) fn parse_dock(args: &[&str]) -> Result<ServerCommand> {
    match args {
        [] => Ok(ServerCommand::Dock(None)),
        [n] => Ok(ServerCommand::Dock(Some(n.parse()?))),
        _ => bail!("usage: /dock [number]"),
    }
}

/// `/waypoint` 能用的子命令；其余在这里就拒绝，不进路标域。
const WAYPOINT_OPS: &[&str] = &[
    "add", "remove", "list", "shared", "beam", "team", "enable", "color", "icon", "select",
];

pub(super) fn parse_waypoint(args: &[&str]) -> Result<ServerCommand> {
    ensure!(
        args.first().is_some_and(|op| WAYPOINT_OPS.contains(op)),
        "usage: /waypoint <add name|remove name|list|shared|beam|team|enable|color|icon|select ...>"
    );
    let line = args.join(" ");
    ensure!(line.len() <= 128, "waypoint command too long");
    Ok(ServerCommand::Waypoint(line))
}
