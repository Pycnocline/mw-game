//! 团队研究页：样本合计、已解锁数和全部研究项（可解锁的在前，其次按缺得少排，已解锁的在最后）；
//! 按钮登记手持样本与解锁。行键 `research.研究项` 的值是还缺的谐质，`research_state.研究项` 的值是状态词。
//!
//! 按钮不是站点命令（研究是无坐标的团队系统）：客户端按按钮键走玩家意图通道
//! （`register` 带手持格号，`unlock:研究项` 带研究项）。行值里的谐质用稳定键，由客户端翻译。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_magic::{ResearchDesk, TeamResearch, RESEARCH_ID, RESEARCH_NEEDS};
use mw_runtime::sites::SiteViews;
use mw_runtime::World;

/// 页面上最多列出的解锁按钮数。
const BUTTONS: usize = 5;

fn parts(list: &[(&str, u32)]) -> SiteValue {
    if list.is_empty() {
        return SiteValue::Key("empty".into());
    }
    let words: Vec<String> = list.iter().map(|(e, n)| format!("{e} {n}")).collect();
    SiteValue::Text(words.join(","))
}

fn action(key: String) -> SiteAction {
    SiteAction {
        key: key.into(),
        target: RESEARCH_ID.into(),
        op: "intent".into(),
        args: "".into(),
    }
}

fn state_row(id: &str, word: &'static str) -> (std::borrow::Cow<'static, str>, SiteValue) {
    (
        format!("research_state.{id}").into(),
        SiteValue::Key(word.into()),
    )
}

pub(super) fn page(sim: &World, [x, y, z]: [i32; 3]) -> Option<SitePage> {
    let (_, desks) = sim.snapshot::<SiteViews<ResearchDesk>>()?;
    desks.get(&mw_runtime::BlockPos::new(x, y, z))?;
    let (_, team) = sim.snapshot::<TeamResearch>()?;
    let mut locked: Vec<(&str, Vec<(&str, u32)>)> = RESEARCH_NEEDS
        .iter()
        .filter(|(id, _)| !team.is_unlocked(id))
        .map(|&(id, _)| (id, team.shortfall(id).unwrap_or_default()))
        .collect();
    // 缺得少的排前面；同样多按需求表顺序。
    locked.sort_by_key(|(_, gap)| gap.iter().map(|(_, n)| n).sum::<u32>());
    let done = RESEARCH_NEEDS.len() - locked.len();
    let mut rows = vec![
        (
            "samples".into(),
            SiteValue::Text(team.samples().to_string()),
        ),
        ("totals".into(), parts(&team.total_parts())),
        (
            "unlocked".into(),
            SiteValue::Text(format!("{done} / {}", RESEARCH_NEEDS.len())),
        ),
    ];
    for (id, gap) in &locked {
        rows.push(if gap.is_empty() {
            state_row(id, "research_ready")
        } else {
            (format!("research.{id}").into(), parts(gap))
        });
    }
    rows.extend(
        RESEARCH_NEEDS
            .iter()
            .filter(|(id, _)| team.is_unlocked(id))
            .map(|(id, _)| state_row(id, "research_done")),
    );
    let mut actions = vec![action("register".into())];
    actions.extend(
        locked
            .iter()
            .filter(|(_, gap)| gap.is_empty())
            .take(BUTTONS)
            .map(|(id, _)| action(format!("unlock:{id}"))),
    );
    Some(SitePage {
        kind: "research".into(),
        rows,
        actions,
    })
}
