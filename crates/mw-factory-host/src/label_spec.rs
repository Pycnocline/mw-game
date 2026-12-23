//! 打标器经工厂命令打标：联机客户端发 `Configure`，和其他机器设置一样记日志、可重放。
//!
//! 文本是 `label:标签:图标:颜色:名称`，图标和颜色没选时写 `-`。名称放最后，里面可以有冒号。
//! 打标沿整张相连的同类管网，需要看世界，所以差量落下时只记下来，宿主随后调
//! [`FactoryState::flush_labels`]。

use crate::FactoryState;
use mw_logistics::tag::Tag;
use mw_logistics::tag_look::{TagLook, NAME_MAX};
use mw_mod_logistics::site::LabelerAction;
use mw_world::{BlockPos, World};

const PREFIX: &str = "label:";
/// 一次下发的管线格和标签外观上限。
pub const MAX_LABEL_CELLS: usize = 512;
/// 见 [`MAX_LABEL_CELLS`]。
pub const MAX_LABEL_LOOKS: usize = 128;

/// 联机客户端打开标签选择器要用的数据。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LabelMarks {
    /// 最小的空闲标签号；0 表示服务端没给。
    pub free: Tag,
    /// 设过外观的标签。
    pub looks: Vec<(Tag, TagLook)>,
    /// 附近带标签的管线格。
    pub cells: Vec<([i32; 3], Tag)>,
}

/// 打标设置的文本。
pub fn label_item(tag: Tag, look: &TagLook) -> String {
    let opt = |v: Option<u16>| v.map_or_else(|| "-".to_owned(), |v| v.to_string());
    let icon = opt(look.icon);
    let color = opt(look.color.map(u16::from));
    format!("{PREFIX}{tag}:{icon}:{color}:{}", look.name)
}

/// 认一条设置文本。外层 `None` 表示不是打标设置，内层 `None` 表示写错了。
pub fn parse_label(spec: &str) -> Option<Option<(Tag, TagLook)>> {
    let rest = spec.strip_prefix(PREFIX)?;
    let parse = || {
        let mut parts = rest.splitn(4, ':');
        let tag: Tag = parts.next()?.parse().ok().filter(|&t| t != 0)?;
        let icon = match parts.next()? {
            "-" => None,
            v => Some(v.parse().ok()?),
        };
        let color = match parts.next()? {
            "-" => None,
            v => Some(v.parse().ok()?),
        };
        let name = parts.next()?;
        (name.chars().count() <= NAME_MAX).then(|| {
            let name = name.to_owned();
            (tag, TagLook { name, icon, color })
        })
    };
    Some(parse())
}

/// 只能落在管线上的设置（流向、打标）：不是这类返回 `None`，写错了返回 `Some(false)`。
pub(crate) fn pipe_spec(spec: &str) -> Option<bool> {
    let arrow = crate::parse_arrow(spec).map(|a| a.is_some());
    arrow.or_else(|| parse_label(spec).map(|l| l.is_some()))
}

impl FactoryState {
    /// 认得出是打标设置就记下，返回 `true`。
    pub(crate) fn queue_label(&mut self, pos: BlockPos, spec: &str) -> bool {
        let Some(Some((tag, look))) = parse_label(spec) else {
            return false;
        };
        self.pending_labels.push((pos, tag, look));
        true
    }

    /// 把记下的打标落到管网上。
    pub fn flush_labels(&mut self, world: &World) {
        for (pos, tag, look) in std::mem::take(&mut self.pending_labels) {
            let action = LabelerAction::Network(pos);
            // 名称长度在认文本时已经核对过。
            let _ = self.conduits.apply_choice(world, tag, look, &action);
        }
    }

    /// `center` 各轴 `radius` 格以内带标签的管线，连同全部外观和一个空闲号。
    pub fn label_marks(&self, center: [i32; 3], radius: i32) -> LabelMarks {
        let near = |p: BlockPos| {
            let d = [p.x - center[0], p.y - center[1], p.z - center[2]];
            d.iter().all(|v| v.abs() <= radius)
        };
        let mut cells: Vec<_> = self
            .conduits
            .tags()
            .entries()
            .filter(|&(p, _)| near(p))
            .map(|(p, t)| ([p.x, p.y, p.z], t))
            .collect();
        cells.sort_unstable();
        cells.truncate(MAX_LABEL_CELLS);
        let looks = self.conduits.looks().entries().take(MAX_LABEL_LOOKS);
        LabelMarks {
            free: self.conduits.free_tag(),
            looks: looks.map(|(t, l)| (t, l.clone())).collect(),
            cells,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_text_round_trips_and_rejects_bad_input() {
        let look = TagLook {
            name: "铁:线".into(),
            icon: Some(3),
            color: None,
        };
        let text = label_item(7, &look);
        assert_eq!(parse_label(&text), Some(Some((7, look))));
        assert_eq!(parse_label("label:0:-:-:x"), Some(None));
        assert_eq!(parse_label("label:1:-:-"), Some(None));
        assert_eq!(parse_label("arrow:1"), None);
    }
}
