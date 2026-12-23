//! 准星信息的采集需求行：方块要什么工具、手持够不够。判定规则在 `mw_items::tools_look_at_info_later`。

use crate::look_extra::LookLine;
use mw_items::tools_look_at_info_later::{harvest_check, HarvestCheck};
use mw_world::{HarvestReq, MiningTool, ToolKind};

fn class_key(kind: ToolKind) -> &'static str {
    match kind {
        ToolKind::Pickaxe => "pickaxe",
        ToolKind::Axe => "axe",
        ToolKind::Shovel => "shovel",
        ToolKind::Shears => "shears",
    }
}

/// 方块没有采集门槛时不出这一行。
pub(crate) fn harvest_line(req: Option<HarvestReq>, held: Option<MiningTool>) -> Option<LookLine> {
    let req = req.filter(|r| r.min_tier > 0)?;
    let class = class_key(req.kind);
    let check = harvest_check(
        class,
        req.min_tier,
        held.map(|t| (class_key(t.kind), t.tier)),
    );
    if req.kind == ToolKind::Shears {
        let key = if check == HarvestCheck::Qualified {
            "play.look.harvest.shears_ok"
        } else {
            "play.look.harvest.shears_clear"
        };
        return Some(LookLine::brief(crate::i18n::tr(key)));
    }
    let name = crate::i18n::tr(&format!("play.look.tool.{class}"));
    let need = req.min_tier.to_string();
    let args = [("class", name.as_str()), ("need", need.as_str())];
    let text = match check {
        HarvestCheck::Qualified => crate::i18n::tr_args("play.look.harvest.ok", &args),
        HarvestCheck::NoTool => crate::i18n::tr_args("play.look.harvest.no_tool", &args),
        HarvestCheck::WrongClass => crate::i18n::tr_args("play.look.harvest.wrong_class", &args),
        HarvestCheck::TierTooLow { have, .. } => {
            let have = have.to_string();
            crate::i18n::tr_args(
                "play.look.harvest.low_tier",
                &[
                    ("class", name.as_str()),
                    ("need", need.as_str()),
                    ("have", have.as_str()),
                ],
            )
        }
    };
    // 只写“几级”看不出该做哪把镐，没达标时把名字写出来。
    let pick = match (req.kind, check) {
        (_, HarvestCheck::Qualified) => None,
        (ToolKind::Pickaxe, _) if req.min_tier <= 3 => Some(req.min_tier),
        _ => None,
    };
    let text = match pick {
        Some(n) => crate::i18n::tr_args(&format!("play.look.harvest.pick_{n}"), &[("line", &text)]),
        None => text,
    };
    Some(LookLine::brief(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(kind: ToolKind, tier: u8) -> MiningTool {
        MiningTool {
            kind,
            tier,
            speed_pct: 100,
        }
    }

    #[test]
    fn harvest_line_reports_each_outcome() {
        let req = Some(HarvestReq {
            kind: ToolKind::Pickaxe,
            min_tier: 2,
        });
        let text = |held| harvest_line(req, held).unwrap().text;
        assert_eq!(
            text(Some(tool(ToolKind::Pickaxe, 3))),
            "采集：已满足（镐 2 级）"
        );
        assert_eq!(text(None), "采集：需要镐 2 级，当前没拿工具（做铜镐）");
        assert_eq!(
            text(Some(tool(ToolKind::Axe, 3))),
            "采集：需要镐 2 级，手持工具类别不符（做铜镐）"
        );
        assert_eq!(
            text(Some(tool(ToolKind::Pickaxe, 1))),
            "采集：需要镐 2 级，手持只有 1 级（做铜镐）"
        );
        assert!(harvest_line(None, None).is_none());
        // 顺手工具（min_tier=0）不设门槛，不出采集需求提示行。
        assert!(harvest_line(
            Some(HarvestReq {
                kind: ToolKind::Axe,
                min_tier: 0,
            }),
            None
        )
        .is_none());
        // 准星提示是否合格必须与 mw_world::can_harvest 一致（含剪刀）。
        let reqs = [
            HarvestReq {
                kind: ToolKind::Pickaxe,
                min_tier: 2,
            },
            HarvestReq {
                kind: ToolKind::Shears,
                min_tier: 1,
            },
        ];
        let tools = [
            None,
            Some(tool(ToolKind::Pickaxe, 1)),
            Some(tool(ToolKind::Pickaxe, 2)),
            Some(tool(ToolKind::Axe, 3)),
            Some(tool(ToolKind::Shears, 1)),
        ];
        for r in reqs {
            for t in tools {
                let line = harvest_line(Some(r), t).unwrap().text;
                let ok = line.starts_with("采集：已满足") || line.starts_with("采集：可完整采集");
                assert_eq!(ok, mw_world::can_harvest(Some(r), t), "{r:?} {t:?}: {line}");
            }
        }
        let shears_req = Some(HarvestReq {
            kind: ToolKind::Shears,
            min_tier: 1,
        });
        assert_eq!(
            harvest_line(shears_req, Some(tool(ToolKind::Shears, 1)))
                .unwrap()
                .text,
            "采集：可完整采集（剪刀）"
        );
        for held in [
            None,
            Some(tool(ToolKind::Axe, 3)),
            Some(tool(ToolKind::Pickaxe, 3)),
        ] {
            let line = harvest_line(shears_req, held).unwrap().text;
            assert_eq!(line, "采集：可清除（完整采集需剪刀）", "{held:?}");
        }
    }
}
