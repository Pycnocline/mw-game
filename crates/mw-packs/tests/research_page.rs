//! 研究页。手算期望：列出全部 27 项，开局缺得最少的四项依次是谐质基础（8）、谐场勘测（12）、
//! 注谐入门（16）、谐质联网（16）；只有“登记样本”按钮。登记 rigid 4、flow 4 的样本后谐质基础可解锁、
//! 排在最前并出现它的解锁按钮，解锁后排到最后；
//! 不是研究台的坐标没有页面。
#![cfg(feature = "magic")]

use mw_packs::{describe_site, has_site_page, pack_sites, SiteValue};
use mw_runtime::{RawCmd, World, WorldConfig};

fn send(sim: &mut World, op: u64, target: &str, text: &str) {
    sim.submit(RawCmd {
        player: 1,
        op,
        expected_revision: sim.revision(target).unwrap(),
        target: target.into(),
        payload: text.as_bytes().to_vec(),
    })
    .unwrap();
}

fn keys<'a>(rows: &'a [(std::borrow::Cow<'static, str>, SiteValue)]) -> Vec<&'a str> {
    rows.iter().map(|r| r.0.as_ref()).collect()
}

#[test]
fn research_desk_shows_progress_and_offers_ready_unlocks() {
    assert!(has_site_page("base:research_desk"));
    let mut sim = pack_sites().modules.build(WorldConfig::default()).unwrap();
    assert!(describe_site(&sim, [1, 2, 3]).is_none());
    send(&mut sim, 1, "base:research_desk_site", "place 1 2 3");
    let page = describe_site(&sim, [1, 2, 3]).unwrap();
    assert_eq!(page.kind, "research");
    assert_eq!(page.rows.len(), 3 + 27);
    assert_eq!(
        keys(&page.rows)[..7],
        [
            "samples",
            "totals",
            "unlocked",
            "research.base:research_essence_basic",
            "research.base:research_field_basic",
            "research.base:research_infusion_basic",
            "research.base:research_network_link",
        ]
    );
    assert_eq!(page.rows[2].1, SiteValue::Text("0 / 27".into()));
    assert_eq!(page.actions.len(), 1);
    send(
        &mut sim,
        2,
        "base:research_store",
        "register base:a rigid 4 flow 4",
    );
    let page = describe_site(&sim, [1, 2, 3]).unwrap();
    assert_eq!(page.rows[1].1, SiteValue::Text("rigid 4,flow 4".into()));
    let actions: Vec<&str> = page.actions.iter().map(|a| a.key.as_ref()).collect();
    assert_eq!(actions, ["register", "unlock:base:research_essence_basic"]);
    assert_eq!(page.rows[3].0, "research_state.base:research_essence_basic");
    send(
        &mut sim,
        3,
        "base:research_store",
        "unlock base:research_essence_basic",
    );
    let page = describe_site(&sim, [1, 2, 3]).unwrap();
    assert_eq!(page.rows[2].1, SiteValue::Text("1 / 27".into()));
    assert_eq!(
        page.rows.last().unwrap(),
        &(
            "research_state.base:research_essence_basic".into(),
            SiteValue::Key("research_done".into())
        )
    );
    assert!(describe_site(&sim, [0, 0, 0]).is_none());
}
