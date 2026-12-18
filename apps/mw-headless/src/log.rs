//! 命令按游戏步号升序，同一步内保留文件顺序。重进时略过已经推进的前缀。

use mw_mod_power::POWER_ID;
use mw_runtime::RawCmd;
use std::path::Path;

pub(crate) struct Entry {
    pub line: usize,
    pub step: u64,
    pub command: RawCmd,
}

pub(crate) fn read(path: Option<&Path>, start: u64) -> Result<Vec<Entry>, String> {
    let Some(path) = path else {
        return Ok(Vec::new());
    };
    let text = std::fs::read_to_string(path).map_err(|e| format!("读取日志 {path:?} 失败，{e}"))?;
    let mut entries = Vec::new();
    let mut previous = 0;
    for (i, row) in text.lines().enumerate() {
        let line = i + 1;
        let row = row.split('#').next().unwrap_or_default().trim();
        if row.is_empty() {
            continue;
        }
        let mut fields = row.split_ascii_whitespace();
        let mut number = || {
            fields
                .next()
                .and_then(|v| v.parse().ok())
                .ok_or_else(|| format!("日志第 {line} 行需要步号、玩家、操作号和预期修订"))
        };
        let step = number()?;
        if step < previous {
            return Err(format!("日志第 {line} 行步号逆序"));
        }
        previous = step;
        let player = number()?;
        let op = number()?;
        let expected_revision = number()?;
        if step >= start {
            let mut fields = fields.peekable();
            let target = if fields.peek().is_some_and(|s| s.starts_with("base:")) {
                fields.next().unwrap()
            } else {
                POWER_ID
            };
            entries.push(Entry {
                line,
                step,
                command: RawCmd {
                    player,
                    op,
                    expected_revision,
                    target: target.into(),
                    payload: fields.collect::<Vec<_>>().join(" ").into_bytes(),
                },
            });
        }
    }
    Ok(entries)
}
