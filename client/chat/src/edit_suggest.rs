//! 区域体素编辑命令（`//<子命令>` 与 `/edit <子命令>`）的 Tab 补全。

const SUBCMDS: &str = concat!(
    "brush contract copy cut cyl desel distr drain expand faces flip hcyl help hollow ",
    "hpyramid hsphere inset line move naturalize outset overlay paste pos1 pos2 pyramid ",
    "redo replace rotate sel set shift size smooth sphere stack undo walls wand",
);
const BRUSH_MODES: &[&str] = &["cyl", "off", "smooth", "sphere"];
const DIRS: &[&str] = &["down", "east", "me", "north", "south", "up", "west"];
const SWITCH: &[&str] = &["off", "on"];

/// 若输入行是 `//...` 或 `/edit ...`（含别名 `/e ...`），返回其补全候选。
pub fn try_suggest(line: &str, allow_cheats: bool) -> Option<Vec<String>> {
    if let Some(rest) = line.strip_prefix("//") {
        return Some(suggest_edit("//", rest, allow_cheats));
    }
    let body = line.strip_prefix('/')?;
    let ends_space = body.ends_with(char::is_whitespace);
    let words: Vec<&str> = body.split_whitespace().collect();
    let head = words.first()?;
    if (words.len() > 1 || ends_space) && crate::spec::find(head).is_some_and(|s| s.name == "edit")
    {
        let prefix = format!("/{head} ");
        return Some(suggest_edit_args(
            &prefix,
            &words[1..],
            ends_space,
            allow_cheats,
        ));
    }
    None
}

/// 补全 `//` 之后的编辑子命令及固定选项。
pub fn suggest_edit(prefix: &str, rest: &str, allow_cheats: bool) -> Vec<String> {
    let ends_space = rest.ends_with(char::is_whitespace);
    let args: Vec<&str> = rest.split_whitespace().collect();
    suggest_edit_args(prefix, &args, ends_space, allow_cheats)
}

/// 补全 `/edit ` 或 `//` 后的参数切片。
pub fn suggest_edit_args(
    prefix_head: &str,
    args: &[&str],
    ends_space: bool,
    allow_cheats: bool,
) -> Vec<String> {
    if !allow_cheats {
        return Vec::new();
    }
    let (done, partial) = match (args.len(), ends_space) {
        (0, _) => (0, ""),
        (1, false) => (0, args[0]),
        (n, true) => (n, ""),
        (n, false) => (n - 1, args[n - 1]),
    };
    let needle = partial.to_lowercase();
    let prefix = if done == 0 {
        prefix_head.to_string()
    } else {
        format!("{prefix_head}{} ", args[..done].join(" "))
    };
    let mut out: Vec<String> = if done == 0 {
        SUBCMDS
            .split_ascii_whitespace()
            .filter(|w| w.starts_with(&needle))
            .map(|w| format!("{prefix}{w}"))
            .collect()
    } else {
        let pool: &[&str] = match (args[0].to_lowercase().as_str(), done) {
            ("wand", 1) => SWITCH,
            ("brush", 1) => BRUSH_MODES,
            ("flip", 1) => DIRS,
            ("expand" | "contract" | "shift" | "stack" | "move", 2) => DIRS,
            _ => &[],
        };
        pool.iter()
            .filter(|w| w.starts_with(&needle))
            .map(|w| format!("{prefix}{w}"))
            .collect()
    };
    out.sort();
    out
}
