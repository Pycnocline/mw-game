//! 命令表：名字、别名、用法和说明，用于帮助文本和补全。

pub struct Spec {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub usage: &'static str,
    pub help: &'static str,
    /// 是否需要开启作弊或处于创造模式。
    pub privileged: bool,
}

impl Spec {
    /// Returns the localized command usage string.
    pub fn usage_text(&self) -> String {
        crate::i18n::tr(&format!("chat.cmd.{}.usage", self.name))
    }

    /// Returns the localized command help description.
    pub fn help_text(&self) -> String {
        crate::i18n::tr(&format!("chat.cmd.{}.help", self.name))
    }
}

pub const SPECS: &[Spec] = &[
    Spec {
        name: "help",
        aliases: &["?"],
        usage: "/help [command]",
        help: "chat.cmd.help.help",
        privileged: false,
    },
    Spec {
        name: "gamemode",
        aliases: &["gm"],
        usage: "/gamemode <survival|creative>",
        help: "chat.cmd.gamemode.help",
        privileged: true,
    },
    Spec {
        name: "tp",
        aliases: &["teleport"],
        usage: "/tp [@s] <x> <y> <z> | spawn | home | <waypoint>",
        help: "chat.cmd.tp.help",
        privileged: true,
    },
    Spec {
        name: "spawn",
        aliases: &[],
        usage: "/spawn",
        help: "chat.cmd.spawn.help",
        privileged: false,
    },
    Spec {
        name: "home",
        aliases: &[],
        usage: "/home",
        help: "chat.cmd.home.help",
        privileged: false,
    },
    Spec {
        name: "sethome",
        aliases: &[],
        usage: "/sethome",
        help: "chat.cmd.sethome.help",
        privileged: false,
    },
    Spec {
        name: "time",
        aliases: &[],
        usage: "/time <set time|add hours|query|stop|start>",
        help: "chat.cmd.time.help",
        privileged: true,
    },
    Spec {
        name: "weather",
        aliases: &[],
        usage: "/weather <clear|rain|thunder|ns:path>",
        help: "chat.cmd.weather.help",
        privileged: true,
    },
    Spec {
        name: "give",
        aliases: &[],
        usage: "/give [@s] <item> [count]",
        help: "chat.cmd.give.help",
        privileged: true,
    },
    Spec {
        name: "setblock",
        aliases: &[],
        usage: "/setblock <x> <y> <z> <block>",
        help: "chat.cmd.setblock.help",
        privileged: true,
    },
    Spec {
        name: "clear",
        aliases: &[],
        usage: "/clear",
        help: "chat.cmd.clear.help",
        privileged: true,
    },
    Spec {
        name: "fly",
        aliases: &[],
        usage: "/fly [on|off]",
        help: "chat.cmd.fly.help",
        privileged: true,
    },
    Spec {
        name: "speed",
        aliases: &[],
        usage: "/speed <0.1 to 10>",
        help: "chat.cmd.speed.help",
        privileged: true,
    },
    Spec {
        name: "pos",
        aliases: &["coords"],
        usage: "/pos",
        help: "chat.cmd.pos.help",
        privileged: false,
    },
    Spec {
        name: "seed",
        aliases: &[],
        usage: "/seed",
        help: "chat.cmd.seed.help",
        privileged: false,
    },
    Spec {
        name: "cheats",
        aliases: &[],
        usage: "/cheats [on|off]",
        help: "chat.cmd.cheats.help",
        privileged: false,
    },
    Spec {
        name: "map",
        aliases: &[],
        usage: "/map",
        help: "chat.cmd.map.help",
        privileged: false,
    },
    Spec {
        name: "minimap",
        aliases: &[],
        usage: "/minimap [on|off]",
        help: "chat.cmd.minimap.help",
        privileged: false,
    },
    Spec {
        name: "waypoint",
        aliases: &["wp"],
        usage: "/waypoint <add name|remove name|list>",
        help: "chat.cmd.waypoint.help",
        privileged: false,
    },
    Spec {
        name: "me",
        aliases: &[],
        usage: "/me <action>",
        help: "chat.cmd.me.help",
        privileged: false,
    },
    Spec {
        name: "clearchat",
        aliases: &["cls"],
        usage: "/clearchat",
        help: "chat.cmd.clearchat.help",
        privileged: false,
    },
    Spec {
        name: "kill",
        aliases: &[],
        usage: "/kill",
        help: "chat.cmd.kill.help",
        privileged: true,
    },
    Spec {
        name: "heal",
        aliases: &[],
        usage: "/heal [amount]",
        help: "chat.cmd.heal.help",
        privileged: true,
    },
    Spec {
        name: "diet",
        aliases: &[],
        usage: "/diet [relaxed|standard|strict]",
        help: "chat.cmd.diet.help",
        privileged: false,
    },
    Spec {
        name: "ring",
        aliases: &[],
        usage: "/ring [go|clear]",
        help: "chat.cmd.ring.help",
        privileged: true,
    },
    Spec {
        name: "vehicle",
        aliases: &["craft"],
        usage: "/vehicle [car|airship|boat|plane]",
        help: "chat.cmd.vehicle.help",
        privileged: true,
    },
    Spec {
        name: "dim",
        aliases: &["dimension"],
        usage: "/dim [id]",
        help: "chat.cmd.dim.help",
        privileged: true,
    },
    Spec {
        name: "spawnpoint",
        aliases: &["setspawn"],
        usage: "/spawnpoint",
        help: "chat.cmd.spawnpoint.help",
        privileged: true,
    },
    Spec {
        name: "edit",
        aliases: &["e"],
        usage: "/edit <subcmd> ... (or //<subcmd> ...)",
        help: "chat.cmd.edit.help",
        privileged: true,
    },
];

/// 按名字或别名找命令。
pub fn find(name: &str) -> Option<&'static Spec> {
    let name = name.to_lowercase();
    SPECS
        .iter()
        .find(|s| s.name == name || s.aliases.contains(&name.as_str()))
}

/// 按是否允许作弊过滤后的命令列表。
pub fn allowed_specs(allow_cheats: bool) -> impl Iterator<Item = &'static Spec> {
    SPECS.iter().filter(move |s| allow_cheats || !s.privileged)
}

const MODES: &[&str] = &["survival", "creative"];
const TIMES: &[&str] = &["set", "add", "query", "stop", "start"];
const TIME_VALUES: &[&str] = &["day", "noon", "night", "midnight", "sunrise", "sunset"];
const WEATHERS: &[&str] = &["clear", "rain", "thunder"];
const SWITCH: &[&str] = &["on", "off"];
const WAYPOINT: &[&str] = &["add", "remove", "list"];
const SELECTORS: &[&str] = &["@s"];

/// 输入行的补全候选（整行替换后的样子），按字母排序。只补全命令名、固定选项词和 `@s` 选择器。
pub fn suggest(line: &str) -> Vec<String> {
    suggest_for(line, true)
}

/// 同 [`suggest`]，但按是否允许作弊过滤顶层命令名和 `/help` 参数。
pub fn suggest_for(line: &str, allow_cheats: bool) -> Vec<String> {
    if let Some(out) = crate::edit::try_suggest(line, allow_cheats) {
        return out;
    }
    let Some(body) = line.strip_prefix('/') else {
        return Vec::new();
    };
    let ends_space = body.ends_with(char::is_whitespace);
    let words: Vec<&str> = body.split_whitespace().collect();
    let (head, done, partial) = match (words.len(), ends_space) {
        (0, _) => (None, 0, ""),
        (1, false) => (None, 0, words[0]),
        (n, true) => (Some(words[0]), n, ""),
        (n, false) => (Some(words[0]), n - 1, words[n - 1]),
    };
    let pool: Vec<&str> = match head {
        None => allowed_specs(allow_cheats).map(|s| s.name).collect(),
        Some(h) => match (find(h).map(|s| s.name), done) {
            (Some("gamemode"), 1) => MODES.to_vec(),
            (Some("time"), 1) => TIMES.to_vec(),
            (Some("time"), 2) if words.get(1) == Some(&"set") => TIME_VALUES.to_vec(),
            (Some("weather"), 1) => WEATHERS.to_vec(),
            (Some("fly" | "minimap" | "cheats"), 1) => SWITCH.to_vec(),
            (Some("waypoint"), 1) => WAYPOINT.to_vec(),
            (Some("tp" | "give"), 1) => SELECTORS.to_vec(),
            (Some("help"), 1) => allowed_specs(allow_cheats).map(|s| s.name).collect(),
            _ => Vec::new(),
        },
    };
    let prefix: String = if done == 0 {
        "/".into()
    } else {
        format!("/{} ", words[..done].join(" "))
    };
    let mut out: Vec<String> = pool
        .into_iter()
        .filter(|w| w.starts_with(&partial.to_lowercase()))
        .map(|w| format!("{prefix}{w}"))
        .collect();
    out.sort();
    out
}
