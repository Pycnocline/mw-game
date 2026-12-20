//! 服务端斜杠命令的参数解析与轻量权威世界状态。

use super::srv_cmd::{ServerCommand, ServerTimeOp};
use anyhow::{bail, ensure, Result};
use mw_session::PlayerId;
use std::collections::{BTreeMap, VecDeque};

/// 单次 `/give` 允许的最大数量。
const MAX_GIVE_COUNT: u32 = 4096;
/// `/tp` 允许的绝对坐标上限。
const MAX_COORD_ABS: f64 = 30_000_000.0;
/// 服务端记录待交接 `/give` 的有界队列容量。
const MAX_GRANT_LOG: usize = 256;

/// 服务端权威托管的轻量世界与命令状态（环境时间、天气、玩家位置与待交接物品记录）。
pub(super) struct ServerWorldState {
    pub(super) time_hours: f32,
    pub(super) time_frozen: bool,
    pub(super) weather: String,
    pub(super) env_revision: u64,
    pub(super) player_positions: BTreeMap<PlayerId, [f64; 3]>,
    pub(super) give_seq: u64,
    pub(super) granted_items: VecDeque<(u64, PlayerId, String, u32)>,
}

impl Default for ServerWorldState {
    fn default() -> Self {
        Self {
            time_hours: 8.0,
            time_frozen: false,
            weather: "clear".to_owned(),
            env_revision: 0,
            player_positions: BTreeMap::new(),
            give_seq: 0,
            granted_items: VecDeque::new(),
        }
    }
}

impl ServerWorldState {
    pub(super) fn record_give(&mut self, player: PlayerId, item: &str, count: u32) -> u64 {
        self.give_seq = self.give_seq.saturating_add(1);
        if self.granted_items.len() >= MAX_GRANT_LOG {
            self.granted_items.pop_front();
        }
        self.granted_items
            .push_back((self.give_seq, player, item.to_owned(), count));
        self.give_seq
    }
}

pub(super) fn parse_setblock(args: &[&str]) -> Result<ServerCommand> {
    let &[xs, ys, zs, block] = args else {
        bail!("usage: /setblock <x> <y> <z> <block>");
    };
    let pos = [xs.parse()?, ys.parse()?, zs.parse()?];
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

pub(super) fn parse_tp(args: &[&str]) -> Result<ServerCommand> {
    let &[xs, ys, zs] = args else {
        bail!("usage: /tp <x> <y> <z>");
    };
    let pos = [xs.parse::<f64>()?, ys.parse::<f64>()?, zs.parse::<f64>()?];
    ensure!(
        pos.iter()
            .all(|v| v.is_finite() && v.abs() <= MAX_COORD_ABS),
        "teleport coordinates out of range"
    );
    Ok(ServerCommand::Tp { pos })
}

pub(super) fn parse_time(args: &[&str]) -> Result<ServerCommand> {
    let op = match *args {
        ["query"] => ServerTimeOp::Query,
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
