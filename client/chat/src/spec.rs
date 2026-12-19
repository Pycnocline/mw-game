//! 命令表：名字、别名、用法和说明，用于帮助文本和补全。

pub struct Spec {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub usage: &'static str,
    pub help: &'static str,
    /// 是否需要开启作弊或处于创造模式。
    pub privileged: bool,
}

pub const SPECS: &[Spec] = &[
    Spec {
        name: "help",
        aliases: &["?"],
        usage: "/help [命令]",
        help: "列出命令，或查看某条命令的用法",
        privileged: false,
    },
    Spec {
        name: "gamemode",
        aliases: &["gm"],
        usage: "/gamemode <survival|creative>",
        help: "切换生存或创造模式（s、c、0、1 也行）",
        privileged: true,
    },
    Spec {
        name: "tp",
        aliases: &["teleport"],
        usage: "/tp [@s] <x> <y> <z> | spawn | home | <路标名>",
        help: "传送；坐标可用 ~ 表示相对当前位置，例如 /tp ~ ~10 ~",
        privileged: true,
    },
    Spec {
        name: "spawn",
        aliases: &[],
        usage: "/spawn",
        help: "回到出生点",
        privileged: false,
    },
    Spec {
        name: "home",
        aliases: &[],
        usage: "/home",
        help: "回到 /sethome 记下的地点",
        privileged: false,
    },
    Spec {
        name: "sethome",
        aliases: &[],
        usage: "/sethome",
        help: "把当前位置记为家",
        privileged: false,
    },
    Spec {
        name: "time",
        aliases: &[],
        usage: "/time <set 时刻|add 小时|query|stop|start>",
        help: "时刻可写 day、noon、night、midnight、sunrise、sunset 或 14:30",
        privileged: true,
    },
    Spec {
        name: "weather",
        aliases: &[],
        usage: "/weather <clear|rain|thunder|命名空间:路径>",
        help: "切换天气，支持晴、雨、雷或已登记的天气标识",
        privileged: true,
    },
    Spec {
        name: "give",
        aliases: &[],
        usage: "/give [@s] <物品> [数量]",
        help: "把物品放进背包（创造模式）",
        privileged: true,
    },
    Spec {
        name: "clear",
        aliases: &[],
        usage: "/clear",
        help: "清空背包（创造模式）",
        privileged: true,
    },
    Spec {
        name: "fly",
        aliases: &[],
        usage: "/fly [on|off]",
        help: "开关飞行（创造模式；也可双击空格）",
        privileged: true,
    },
    Spec {
        name: "speed",
        aliases: &[],
        usage: "/speed <0.1 到 10>",
        help: "移动速度倍率，1 为默认",
        privileged: true,
    },
    Spec {
        name: "pos",
        aliases: &["coords"],
        usage: "/pos",
        help: "显示当前坐标和朝向",
        privileged: false,
    },
    Spec {
        name: "seed",
        aliases: &[],
        usage: "/seed",
        help: "显示世界种子",
        privileged: false,
    },
    Spec {
        name: "cheats",
        aliases: &[],
        usage: "/cheats [on|off]",
        help: "开关作弊：打开后生存模式也能用 /give、/clear 和飞行",
        privileged: false,
    },
    Spec {
        name: "map",
        aliases: &[],
        usage: "/map",
        help: "打开或关闭全屏地图（也可按 M）",
        privileged: false,
    },
    Spec {
        name: "minimap",
        aliases: &[],
        usage: "/minimap [on|off]",
        help: "显示或隐藏小地图",
        privileged: false,
    },
    Spec {
        name: "waypoint",
        aliases: &["wp"],
        usage: "/waypoint <add 名字|remove 名字|list>",
        help: "管理地图上的路标",
        privileged: false,
    },
    Spec {
        name: "me",
        aliases: &[],
        usage: "/me <动作>",
        help: "发一条动作消息",
        privileged: false,
    },
    Spec {
        name: "clearchat",
        aliases: &["cls"],
        usage: "/clearchat",
        help: "清空聊天记录",
        privileged: false,
    },
    Spec {
        name: "kill",
        aliases: &[],
        usage: "/kill",
        help: "自杀（创造模式或作弊开关打开时）",
        privileged: true,
    },
    Spec {
        name: "heal",
        aliases: &[],
        usage: "/heal [点数]",
        help: "回血，不带数就回满（创造模式或作弊开关打开时）",
        privileged: true,
    },
    Spec {
        name: "diet",
        aliases: &[],
        usage: "/diet [relaxed|standard|strict]",
        help: "查看或设置饮食强度：轻松不用吃饭，标准和严格有饱腹条（只能调低，作弊或创造模式下可调高）",
        privileged: false,
    },
    Spec {
        name: "spawnpoint",
        aliases: &["setspawn"],
        usage: "/spawnpoint",
        help: "把当前位置设为重生点",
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
