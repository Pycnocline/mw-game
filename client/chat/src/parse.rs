//! 把一行以 `/` 开头的文本解析成 [`Command`]。错误信息可直接显示给玩家。

use crate::command::*;
use crate::spec::{find, Spec};

fn usage(spec: &Spec) -> String {
    format!("用法：{}", spec.usage)
}

fn coord(word: &str) -> Option<Coord> {
    if let Some(rest) = word.strip_prefix('~') {
        return if rest.is_empty() {
            Some(Coord::Rel(0.0))
        } else {
            rest.parse()
                .ok()
                .filter(|v: &f64| v.is_finite())
                .map(Coord::Rel)
        };
    }
    word.parse()
        .ok()
        .filter(|v: &f64| v.is_finite())
        .map(Coord::Abs)
}

fn switch(word: &str) -> Option<bool> {
    match word.to_lowercase().as_str() {
        "on" | "true" | "开" | "1" => Some(true),
        "off" | "false" | "关" | "0" => Some(false),
        _ => None,
    }
}

fn diet_level(word: &str) -> Option<DietLevel> {
    match word.to_lowercase().as_str() {
        "relaxed" | "easy" | "轻松" => Some(DietLevel::Relaxed),
        "standard" | "normal" | "标准" => Some(DietLevel::Standard),
        "strict" | "hard" | "严格" => Some(DietLevel::Strict),
        _ => None,
    }
}

fn mode(word: &str) -> Option<GameMode> {
    match word.to_lowercase().as_str() {
        "survival" | "s" | "0" | "生存" => Some(GameMode::Survival),
        "creative" | "c" | "1" | "创造" => Some(GameMode::Creative),
        _ => None,
    }
}

/// 时刻：名字、`14:30` 或小时数。
fn time_value(word: &str) -> Option<TimeValue> {
    let named = match word.to_lowercase().as_str() {
        "day" => Some(TimeValue::DAY),
        "noon" => Some(TimeValue::NOON),
        "night" => Some(TimeValue::NIGHT),
        "midnight" => Some(TimeValue::MIDNIGHT),
        "sunrise" => Some(TimeValue::SUNRISE),
        "sunset" => Some(TimeValue::SUNSET),
        _ => None,
    };
    if named.is_some() {
        return named;
    }
    let hours = match word.split_once(':') {
        Some((h, m)) => {
            let (h, m): (f32, f32) = (h.parse().ok()?, m.parse().ok()?);
            if !(0.0..60.0).contains(&m) {
                return None;
            }
            h + m / 60.0
        }
        None => word.parse().ok()?,
    };
    (0.0..24.0).contains(&hours).then_some(TimeValue(hours))
}

fn time(args: &[&str]) -> Option<TimeOp> {
    match args {
        ["query"] => Some(TimeOp::Query),
        ["stop"] => Some(TimeOp::Freeze(true)),
        ["start"] => Some(TimeOp::Freeze(false)),
        ["add", n] => n
            .parse()
            .ok()
            .filter(|v: &f32| v.is_finite())
            .map(TimeOp::Add),
        ["set", v] => time_value(v).map(TimeOp::Set),
        [v] => time_value(v).map(TimeOp::Set),
        _ => None,
    }
}

fn weather(word: &str) -> Option<String> {
    let lower = word.to_lowercase();
    match lower.as_str() {
        "clear" | "晴" => Some("clear".into()),
        "rain" | "雨" => Some("rain".into()),
        "thunder" | "雷" => Some("thunder".into()),
        _ if lower
            .split_once(':')
            .is_some_and(|(ns, p)| !ns.is_empty() && !p.is_empty()) =>
        {
            Some(lower)
        }
        _ => None,
    }
}

fn strip_self_selector<'a>(args: &'a [&'a str]) -> Result<&'a [&'a str], String> {
    match args.first().copied() {
        Some("@s") => Ok(&args[1..]),
        Some(first) if first.starts_with('@') => Err("目前仅支持 @s（本人）选择器".into()),
        _ => Ok(args),
    }
}

fn tp(args: &[&str]) -> Option<TpTarget> {
    match args {
        ["spawn"] => Some(TpTarget::Spawn),
        ["home"] => Some(TpTarget::Home),
        [x, y, z] => Some(TpTarget::Coords([coord(x)?, coord(y)?, coord(z)?])),
        [] => None,
        name if coord(name[0]).is_none() => Some(TpTarget::Waypoint(name.join(" "))),
        _ => None,
    }
}

fn waypoint(args: &[&str]) -> Option<WaypointOp> {
    match args {
        ["list"] => Some(WaypointOp::List),
        ["add", name @ ..] if !name.is_empty() => Some(WaypointOp::Add(name.join(" "))),
        ["remove" | "rm" | "del", name @ ..] if !name.is_empty() => {
            Some(WaypointOp::Remove(name.join(" ")))
        }
        _ => None,
    }
}

/// 解析一行命令（带不带开头的 `/` 都行）。
pub fn parse(line: &str) -> Result<Command, String> {
    let line = line.trim().trim_start_matches('/');
    let mut words = line.split_whitespace();
    let Some(head) = words.next() else {
        return Err("请输入命令，/help 查看列表".into());
    };
    let args: Vec<&str> = words.collect();
    let Some(spec) = find(head) else {
        return Err(format!("未知命令“{head}”，/help 查看列表"));
    };
    let bad = || usage(spec);
    let no_args = |c: Command| if args.is_empty() { Ok(c) } else { Err(bad()) };
    match spec.name {
        "help" => match args.as_slice() {
            [] => Ok(Command::Help(None)),
            [one] => Ok(Command::Help(Some((*one).to_lowercase()))),
            _ => Err(bad()),
        },
        "gamemode" => match args.as_slice() {
            [m] => mode(m).map(Command::Gamemode).ok_or_else(bad),
            _ => Err(bad()),
        },
        "tp" => {
            let args = strip_self_selector(&args)?;
            tp(args).map(Command::Tp).ok_or_else(bad)
        }
        "spawn" => no_args(Command::Tp(TpTarget::Spawn)),
        "home" => no_args(Command::Tp(TpTarget::Home)),
        "sethome" => no_args(Command::SetHome),
        "time" => time(&args).map(Command::Time).ok_or_else(bad),
        "weather" => match args.as_slice() {
            [w] => weather(w).map(Command::Weather).ok_or_else(bad),
            _ => Err(bad()),
        },
        "give" => match strip_self_selector(&args)? {
            [item] => Ok(Command::Give {
                item: (*item).into(),
                count: 1,
            }),
            [item, n] => match n.parse::<u32>() {
                Ok(count) if (1..=9999).contains(&count) => Ok(Command::Give {
                    item: (*item).into(),
                    count,
                }),
                _ => Err("数量要在 1 到 9999 之间".into()),
            },
            _ => Err(bad()),
        },
        "clear" => no_args(Command::Clear),
        "fly" => match args.as_slice() {
            [] => Ok(Command::Fly(None)),
            [s] => switch(s).map(|v| Command::Fly(Some(v))).ok_or_else(bad),
            _ => Err(bad()),
        },
        "speed" => match args.as_slice() {
            [v] => match v.parse::<f32>() {
                Ok(x) if (0.1..=10.0).contains(&x) => Ok(Command::Speed(x)),
                _ => Err("倍率要在 0.1 到 10 之间".into()),
            },
            _ => Err(bad()),
        },
        "pos" => no_args(Command::Pos),
        "seed" => no_args(Command::Seed),
        "cheats" => match args.as_slice() {
            [] => Ok(Command::Cheats(None)),
            [s] => switch(s).map(|v| Command::Cheats(Some(v))).ok_or_else(bad),
            _ => Err(bad()),
        },
        "map" => no_args(Command::Map),
        "minimap" => match args.as_slice() {
            [] => Ok(Command::Minimap(None)),
            [s] => switch(s).map(|v| Command::Minimap(Some(v))).ok_or_else(bad),
            _ => Err(bad()),
        },
        "waypoint" => waypoint(&args).map(Command::Waypoint).ok_or_else(bad),
        "me" if !args.is_empty() => Ok(Command::Me(args.join(" "))),
        "me" => Err(bad()),
        "clearchat" => no_args(Command::ClearChat),
        "kill" => no_args(Command::Kill),
        "diet" => match args.as_slice() {
            [] => Ok(Command::Diet(None)),
            [w] => diet_level(w)
                .map(|l| Command::Diet(Some(l)))
                .ok_or_else(bad),
            _ => Err(bad()),
        },
        "spawnpoint" => no_args(Command::Spawnpoint),
        "heal" => match args.as_slice() {
            [] => Ok(Command::Heal(None)),
            [n] => match n.parse::<u32>() {
                Ok(n) if (1..=1000).contains(&n) => Ok(Command::Heal(Some(n))),
                _ => Err("回复量要在 1 到 1000 之间".into()),
            },
            _ => Err(bad()),
        },
        _ => Err(bad()),
    }
}
