//! 研究页的文字与按钮：行值里的谐质换成名字，登记与解锁走玩家意图通道（单机与联机同一个入口）。

use super::VoxelUi;
use mw_play::{SiteValue, VoxelGame};
use mw_ui::i18n::{tr, tr_args};

const SYSTEM: &str = "base:research_store";

/// `rigid 4,flow 4` 换成带名字的清单；其他文本原样返回。
fn essences(text: &str) -> String {
    let words: Vec<String> = text
        .split(',')
        .map(|part| match part.split_once(' ') {
            Some((key, n)) if n.parse::<u32>().is_ok() => {
                format!("{} {n}", tr(&format!("ui.site.essence.{key}")))
            }
            _ => part.to_owned(),
        })
        .collect();
    words.join("，")
}

/// 一行的文字。
pub(super) fn row(key: &str, value: &SiteValue) -> String {
    let value = match value {
        SiteValue::Text(t) => essences(t),
        SiteValue::Key(k) => tr(&format!("ui.site.value.{k}")),
        SiteValue::Item(k) | SiteValue::Fluid(k) => k.clone(),
    };
    let named = |prefix: &str, line: &str| {
        let id = key.strip_prefix(prefix)?;
        let name = tr(&format!("ui.site.research.{id}"));
        Some(tr_args(line, &[("name", &name), ("v", &value)]))
    };
    named("research.", "ui.site.row.research")
        .or_else(|| named("research_state.", "ui.site.row.research_state"))
        .unwrap_or_else(|| tr_args(&format!("ui.site.row.{key}"), &[("v", &value)]))
}

/// 按钮的文字。
pub(super) fn button(key: &str) -> String {
    if let Some((verb, node)) = key.split_once(':') {
        if verb.starts_with("catalyst_node_") {
            let name = tr(&format!("ui.site.node.{node}"));
            return tr_args(&format!("ui.site.act.{verb}"), &[("name", &name)]);
        }
    }
    match key.strip_prefix("unlock:") {
        Some(id) => {
            let name = tr(&format!("ui.site.research.{id}"));
            tr_args("ui.site.act.unlock", &[("name", &name)])
        }
        None => tr(&format!("ui.site.act.{key}")),
    }
}

impl VoxelUi {
    /// 按研究页按钮；失败时返回给玩家看的提示。联机时结论由服务端用聊天栏告知。
    pub(super) fn press_research(&mut self, game: &mut VoxelGame, key: &str) -> Option<String> {
        let held = self.ui.with_survival(|s| {
            let stack = s.inv.held()?;
            Some((s.inv.selected, s.items.get(stack.item).key.clone()))
        });
        let slot = held.as_ref().map_or(0, |h| h.0);
        let (verb, arg) = match key.strip_prefix("unlock:") {
            Some(id) => ("unlock", id.to_owned()),
            None => ("register", slot.to_string()),
        };
        game.player_intent(SYSTEM, verb, &arg, |n| {
            held.as_ref()
                .filter(|h| h.0 == usize::from(n))
                .map(|h| h.1.clone())
        })
        .err()
        .map(|e| tr_args("desk.vui.site_failed", &[("err", &e)]))
    }
}

#[cfg(test)]
mod tests {
    use super::essences;

    #[test]
    fn progress_and_coordinates_stay_as_written() {
        assert_eq!(essences("3 / 6"), "3 / 6");
        assert_eq!(essences("4 65 -7"), "4 65 -7");
    }
}
