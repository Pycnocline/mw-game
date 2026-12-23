//! 储能塔与解析炉的页面：状态放第一行，缺什么直接写出来。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_endgame_site::{
    Blocked, CatalystReading, CatalystWait, EndgameView, Node, ResolverReading, TowerReading,
    TowerStatus, BATCH_STEPS, FED_STEPS, FULL_STEPS,
};

const TOWER_CORE: &str = "base:vault_core";
const CATALYST_CONTROLLER: &str = "base:catalyst_forge_controller";
const RESOLVER_CONTROLLER: &str = "base:resolver_controller_t";

pub(super) fn is_block(block: &str) -> bool {
    block == TOWER_CORE || block == CATALYST_CONTROLLER || block.starts_with(RESOLVER_CONTROLLER)
}

fn page(kind: &'static str, state: &'static str) -> SitePage {
    SitePage {
        kind: kind.into(),
        rows: vec![("endgame_state".into(), SiteValue::Key(state.into()))],
        actions: Vec::new(),
    }
}

fn text(page: &mut SitePage, key: &'static str, value: String) {
    page.rows.push((key.into(), SiteValue::Text(value)));
}

fn tower(t: &TowerReading) -> SitePage {
    let state = match t.status {
        TowerStatus::Active => "running",
        TowerStatus::MissingStabilizers(_) => "tower_stabilizers",
        TowerStatus::Overfull(_) => "tower_overfull",
    };
    let mut p = page("vault_tower", state);
    match &t.status {
        TowerStatus::Active => {}
        TowerStatus::MissingStabilizers(at) => {
            for [x, y, z] in at {
                text(&mut p, "endgame_gap", format!("{x} {y} {z}"));
            }
        }
        TowerStatus::Overfull(n) => text(&mut p, "endgame_excess", n.to_string()),
    }
    text(&mut p, "endgame_layers", t.layers.to_string());
    text(
        &mut p,
        "endgame_stored",
        format!("{} / {}", t.stored, t.capacity),
    );
    p
}

fn resolver(r: &ResolverReading) -> SitePage {
    // 产物没出清比下一批的缺料更该先处理。
    let (state, missing) = match r.blocked {
        _ if r.owed > 0 => ("resolver_output_full", Some(r.owed)),
        _ if r.running => ("running", None),
        Some(Blocked::LevelTooLow { need, .. }) => ("resolver_level", Some(u64::from(need))),
        Some(Blocked::Samples { missing }) => ("resolver_samples", Some(u64::from(missing))),
        Some(Blocked::WorkingFluid { missing_ml }) => ("resolver_fluid", Some(missing_ml / 1000)),
        Some(Blocked::OutputSpace { .. }) => ("resolver_hot_full", None),
        Some(Blocked::Busy) | None => ("idle", None),
    };
    let mut p = page("resolver", state);
    if let Some(n) = missing {
        text(&mut p, "endgame_short", n.to_string());
    }
    text(&mut p, "endgame_level", r.level.to_string());
    let rings = r.rings;
    text(
        &mut p,
        "endgame_rings",
        format!("{} / {} / {}", rings.compress, rings.lag, rings.stable),
    );
    text(&mut p, "endgame_batches", r.batches.to_string());
    p
}

fn catalyst(r: &CatalystReading) -> SitePage {
    let state = match r.wait {
        _ if r.running => "running",
        Some(CatalystWait::Items) => "catalyst_items",
        Some(CatalystWait::Catalyst) => "catalyst_fluid",
        Some(CatalystWait::ResidueFull) => "catalyst_residue_full",
        Some(CatalystWait::OutputFull) => "catalyst_output_full",
        None => "idle",
    };
    let mut p = page("catalyst_forge", state);
    if let Some(percent) = r.focus {
        text(&mut p, "catalyst_focus", format!("{percent}%"));
    }
    text(&mut p, "endgame_batches", r.batches.to_string());
    milestones(&mut p, r);
    p
}

/// 里程碑三条轨道的进度、剩余点数和每个节点的开关按钮。
fn milestones(p: &mut SitePage, r: &CatalystReading) {
    let next = |v: u64, steps: [u64; 3], unit: u64| match steps.iter().find(|&&s| v < s) {
        Some(s) => format!("{} / {}", v / unit, s / unit),
        None => format!("{}", v / unit),
    };
    let batches = next(u64::from(r.batches), BATCH_STEPS, 1);
    text(p, "catalyst_made", batches);
    text(p, "catalyst_fed", next(r.fed_ml, FED_STEPS, 1000));
    text(
        p,
        "catalyst_full",
        next(r.nodes.full_ms, FULL_STEPS, 60_000),
    );
    let free = r.points().saturating_sub(r.nodes.spent());
    text(p, "catalyst_points", format!("{free} / {}", r.points()));
    for node in Node::ALL {
        if !r.can_toggle(node) {
            continue;
        }
        let verb = if r.nodes.has(node) { "drop" } else { "pick" };
        p.actions.push(SiteAction {
            key: format!("catalyst_node_{verb}:{}", node.key()).into(),
            target: "".into(),
            op: "".into(),
            args: "".into(),
        });
    }
}

/// 终局设备页面。
pub fn endgame_page(view: &EndgameView) -> SitePage {
    match view {
        EndgameView::Tower(t) => tower(t),
        EndgameView::Resolver(r) => resolver(r),
        EndgameView::Catalyst(r) => catalyst(r),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tower_missing_a_stabilizer_says_where() {
        let p = tower(&TowerReading {
            layers: 2,
            capacity: 200,
            stored: 50,
            status: TowerStatus::MissingStabilizers(vec![[1, 2, 3]]),
        });
        assert_eq!(p.rows[0].1, SiteValue::Key("tower_stabilizers".into()));
        assert_eq!(p.rows[1].1, SiteValue::Text("1 2 3".into()));
        assert_eq!(p.rows[3].1, SiteValue::Text("50 / 200".into()));
    }

    #[test]
    fn the_blocks_with_a_page_are_the_two_controllers() {
        assert!(is_block("base:vault_core"));
        assert!(is_block("base:resolver_controller_t5"));
        assert!(!is_block("base:resolver_shell_t5"));
    }
}
