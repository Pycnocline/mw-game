use super::*;
use mw_runtime::{resolve_packs, MemoryStore, ENGINE_VERSION};

fn plan(with: bool) -> PackPlan {
    let manifests = if with {
        vec![mw_mod_waypoints::MANIFEST]
    } else {
        Vec::new()
    };
    resolve_packs(ENGINE_VERSION, &manifests).unwrap()
}

fn server() -> WaypointsServer {
    open(&plan(true), &mut MemoryStore::default())
        .unwrap()
        .unwrap()
}

const MAIN: &str = "base:overworld";

#[test]
fn only_a_plan_with_the_waypoints_pack_gets_a_host() {
    let mut store = MemoryStore::default();
    assert!(open(&plan(false), &mut store).unwrap().is_none());
    assert!(open(&plan(true), &mut store).unwrap().is_some());
}

#[test]
fn add_uses_the_authoritative_position_and_dimension() {
    let mut w = server();
    let (msg, changed) = w
        .run((7, "base:nether", Some([10.7, 64.0, -0.5])), "add 我的 家")
        .unwrap();
    // 向下取整：10.7 到 10，-0.5 到 -1。
    assert_eq!((msg.as_str(), changed), ("waypoint #1 at 10 64 -1", true));
    assert_eq!(w.state.entries(7, "base:nether")[0].wp.name, "我的 家");
    assert!(w.state.entries(7, MAIN).is_empty());
    assert!(w.run((7, MAIN, None), "add 无位置").is_err());
}

#[test]
fn list_and_remove_only_touch_the_callers_own_waypoints_in_this_dimension() {
    let mut w = server();
    w.run((1, MAIN, Some([0.0, 5.0, 0.0])), "add 甲").unwrap();
    w.run((2, MAIN, Some([9.0, 5.0, 9.0])), "add 乙").unwrap();
    w.run((1, MAIN, None), "beam 1 0").unwrap();
    let (list, changed) = w.run((1, MAIN, None), "list").unwrap();
    assert_eq!((list.as_str(), changed), ("#1 甲 0 5 0", false));
    assert!(w.run((1, MAIN, None), "remove 乙").is_err(), "别人的不能删");
    assert!(
        w.run((1, "base:nether", None), "remove 甲").is_err(),
        "别的维度没有"
    );
    w.run((1, MAIN, None), "remove 甲").unwrap();
    assert!(w.state.entries(1, MAIN).is_empty());
    assert_eq!(w.state.entries(2, MAIN).len(), 1);
}

#[test]
fn shared_lists_teammates_team_visible_waypoints_only() {
    let mut w = server();
    w.run((1, MAIN, Some([1.0, 2.0, 3.0])), "add 公共").unwrap();
    w.run((1, MAIN, Some([4.0, 5.0, 6.0])), "add 私人").unwrap();
    w.run((1, MAIN, None), "team 1 1").unwrap();
    let (list, _) = w.run((1, MAIN, None), "shared").unwrap();
    assert_eq!(list, "player 1 #1 公共 1 2 3 beam team");
    // 没装队伍域时别的玩家不是队友。
    assert_eq!(w.run((2, MAIN, None), "shared").unwrap().0, "");
}

#[test]
fn deaths_are_recorded_by_the_server_and_the_state_survives_a_reopen() {
    let mut w = server();
    for i in 0..4 {
        w.record_death(3, MAIN, [i as f32, 70.5, 0.0]);
    }
    let names: Vec<_> = w
        .state
        .entries(3, MAIN)
        .iter()
        .map(|e| e.wp.name.clone())
        .collect();
    assert_eq!(names, ["死亡点 2", "死亡点 3", "死亡点 4"]);
    assert_eq!(w.rev, 4);
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let back = open(&plan(true), &mut store).unwrap().unwrap();
    assert_eq!(back.state.entries(3, MAIN)[2].wp.pos, (3, 70, 0));
}

#[test]
fn unreadable_state_refuses_to_open_and_long_lists_fit_a_receipt() {
    let mut store = MemoryStore::default();
    store.write_state(STATE_DOMAIN, &[1, 2]).unwrap();
    assert!(open(&plan(true), &mut store).is_err());
    let lines: Vec<String> = (0..60)
        .map(|i| format!("#{i} 路标名称很长很长 100 64 100"))
        .collect();
    let text = fit(lines);
    assert!(text.len() <= MESSAGE_MAX + 12 && text.contains("\n... +"));
}

#[test]
fn the_command_line_is_checked_before_it_reaches_the_domain() {
    use crate::authority::grants::{AuthorityGrants, CommandPerm};
    use crate::authority::srv_cmd::ServerCommand;
    let cmd = ServerCommand::parse("/waypoint add 我的 家").unwrap();
    assert_eq!(cmd, ServerCommand::Waypoint("add 我的 家".into()));
    assert_eq!(cmd.required_perm(), CommandPerm::Waypoint);
    assert!(ServerCommand::parse("/waypoint").is_err());
    assert!(
        ServerCommand::parse("/waypoint death 1 2 3").is_err(),
        "死亡点只由服务端记"
    );
    assert!(ServerCommand::parse("/waypoint home 1 2 3").is_err());
    assert!(ServerCommand::parse(&format!("/waypoint add {}", "x".repeat(130))).is_err());
    assert!(AuthorityGrants::new().has_command(PlayerId(9), CommandPerm::Waypoint));
}

#[test]
fn web_marks_are_each_players_enabled_main_world_waypoints() {
    let mut w = server();
    w.run((1, MAIN, Some([1.0, 2.0, 3.0])), "add 甲").unwrap();
    w.run((1, "base:nether", Some([4.0, 5.0, 6.0])), "add 下界")
        .unwrap();
    w.run((2, MAIN, Some([7.0, 8.0, 9.0])), "add 乙").unwrap();
    let marks = w.web_marks();
    assert_eq!(marks[&1], [("甲".to_owned(), 1, 3)]);
    assert_eq!(marks[&2], [("乙".to_owned(), 7, 9)]);
}
