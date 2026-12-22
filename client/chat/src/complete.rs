//! 输入行的候选：命令名和固定选项沿用 [`crate::spec`]，要填物品或方块名的位置按标准名查找。

use crate::spec::suggest_for;
use mw_core::names::{search, Named};

/// 一次最多列出的名字候选。
const MAX_NAMES: usize = 50;

/// 指令里可以填的名字，由宿主在打开聊天框时装好。
#[derive(Clone, Debug, Default)]
pub struct Names {
    /// `/give` 能给的物品。
    pub items: Vec<Named>,
    /// `/setblock` 能放的方块。
    pub blocks: Vec<Named>,
}

/// 一条候选。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hint {
    /// 选中后整行的内容。
    pub line: String,
    /// 名字候选的标准名和显示名；命令和选项词为 `None`。
    pub name: Option<Named>,
}

/// `line` 的候选。名字位置至少要打出一个字才列名字。
pub fn hints(line: &str, allow_cheats: bool, names: &Names) -> Vec<Hint> {
    name_hints(line, allow_cheats, names).unwrap_or_else(|| {
        suggest_for(line, allow_cheats)
            .into_iter()
            .map(|line| Hint { line, name: None })
            .collect()
    })
}

fn name_hints(line: &str, allow_cheats: bool, names: &Names) -> Option<Vec<Hint>> {
    let body = line.strip_prefix('/')?;
    if !allow_cheats || body.ends_with(char::is_whitespace) {
        return None;
    }
    let words: Vec<&str> = body.split_whitespace().collect();
    let (partial, head) = words.split_last()?;
    let list = match (crate::spec::find(head.first()?)?.name, head.len()) {
        ("give", 1) => &names.items,
        ("give", 2) if head[1] == "@s" => &names.items,
        ("setblock", 4) => &names.blocks,
        _ => return None,
    };
    if partial.starts_with('@') {
        return None;
    }
    let prefix = format!("/{}", head.join(" "));
    Some(
        search(list, partial, MAX_NAMES)
            .into_iter()
            .map(|n| Hint {
                line: format!("{prefix} {}", n.id),
                name: Some(n.clone()),
            })
            .collect(),
    )
}
