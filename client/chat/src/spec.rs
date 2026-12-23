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
        name: "gravity",
        aliases: &[],
        usage: "/gravity [20|32]",
        help: "chat.cmd.gravity.help",
        privileged: true,
    },
    Spec {
        name: "tntspeed",
        aliases: &[],
        usage: "/tntspeed <1 to 200>",
        help: "chat.cmd.tntspeed.help",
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
        name: "dock",
        aliases: &[],
        usage: "/dock [number]",
        help: "chat.cmd.dock.help",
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
        usage: "/diet",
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
    Spec {
        name: "forceload",
        aliases: &[],
        usage:
            "/forceload <add [cx cy cz] [rh] [rv]|remove [all|id|cx cy cz]|list|query [cx cy cz]>",
        help: "chat.cmd.forceload.help",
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

pub use crate::suggest::{suggest, suggest_for};
