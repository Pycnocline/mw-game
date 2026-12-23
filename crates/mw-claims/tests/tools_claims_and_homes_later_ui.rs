//! 领地与回家（后期）内容组玩法验收（界面数据部分）：清理预告、挂机、聊天、标题、统计等。

use mw_claims::tools_claims_and_homes_later::*;
use mw_claims::*;
use mw_world::{coord, BlockPos};
use std::collections::BTreeSet;

fn pos(x: i32, z: i32) -> BlockPos {
    BlockPos::new(coord(x), 64, coord(z))
}

fn team_of_two() -> (Registry, TeamId) {
    let mut r = Registry::new();
    let t = r.create_team(1, "group").unwrap();
    r.invite(1, 2, Tier::Member).unwrap();
    r.create_team(9, "rival").unwrap();
    (r, t)
}

#[test]
fn cleanup_notice_thirty_seconds_and_exclusions() {
    let item = |id| GroundItem {
        id,
        dropped_by_player_at: None,
        in_relic_chest: false,
    };
    let mut items: Vec<_> = (0..5).map(item).collect();
    items.push(GroundItem {
        id: 90,
        dropped_by_player_at: None,
        in_relic_chest: true,
    });
    items.push(GroundItem {
        id: 91,
        dropped_by_player_at: Some(99_000),
        in_relic_chest: false,
    });
    let mut c = Cleanup::new(4, 5_000);
    assert_eq!(c.update(&items[..4], 100_000), CleanupEvent::None);
    assert_eq!(
        c.update(&items, 100_000),
        CleanupEvent::Notice { remaining_secs: 30 }
    );
    assert_eq!(
        c.update(&items, 120_500),
        CleanupEvent::Notice { remaining_secs: 10 }
    );
    // 数量回落则取消预告。
    assert_eq!(c.update(&items[..3], 125_000), CleanupEvent::None);
    assert_eq!(
        c.update(&items, 126_000),
        CleanupEvent::Notice { remaining_secs: 30 }
    );
    // 到点：遗物箱内容与刚丢下的物品都不清（91 在 105 秒后已过保护期，清）。
    assert_eq!(
        c.update(&items, 156_000),
        CleanupEvent::Sweep(vec![0, 1, 2, 3, 4, 91])
    );
    assert_eq!(CLEANUP_NOTICE_MS, 30_000);
}

#[test]
fn just_dropped_items_are_spared() {
    let mut c = Cleanup::new(1, 10_000);
    let items = [
        GroundItem {
            id: 1,
            dropped_by_player_at: None,
            in_relic_chest: false,
        },
        GroundItem {
            id: 2,
            dropped_by_player_at: None,
            in_relic_chest: false,
        },
        GroundItem {
            id: 3,
            dropped_by_player_at: Some(125_000),
            in_relic_chest: false,
        },
    ];
    c.update(&items, 100_000);
    assert_eq!(c.update(&items, 130_000), CleanupEvent::Sweep(vec![1, 2]));
}

#[test]
fn afk_players_do_not_count_for_sleep_majority() {
    let mut a = AfkTracker::new(60_000);
    for p in 1..=4 {
        a.touch(p, 0);
    }
    let sleepers: BTreeSet<_> = [1].into();
    assert!(!a.majority_asleep(1_000, &sleepers));
    // 2、3 挂机后只剩 1（睡）与 4：不严格过半。
    a.touch(1, 59_000);
    a.touch(4, 59_000);
    assert!(a.is_afk(2, 60_000) && a.is_afk(3, 60_000));
    assert!(!a.is_afk(4, 60_000));
    assert!(!a.majority_asleep(60_000, &sleepers));
    let two: BTreeSet<_> = [1, 4].into();
    assert!(a.majority_asleep(60_000, &two));
    a.leave(4);
    assert!(a.majority_asleep(60_000, &sleepers));
}

#[test]
fn team_chat_is_private_to_the_team() {
    let (r, t) = team_of_two();
    let mut chat = TeamChat::new();
    chat.say(&r, 1, "hello", 10).unwrap();
    chat.system(t, "joined", 20);
    chat.share_waypoint(&r, 2, pos(1, 2), 30).unwrap();
    assert_eq!(chat.say(&r, 77, "x", 40), Err(ChatError::NotInTeam));
    let lines = chat.read(&r, 2);
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[1].kind, ChatKind::System);
    assert_eq!(
        lines[2].kind,
        ChatKind::Waypoint {
            by: 2,
            at: [1, 64, 2]
        }
    );
    assert!(chat.read(&r, 9).is_empty());
}

#[test]
fn enter_title_flags_and_claim_views() {
    let (mut r, t) = team_of_two();
    r.claim(1, Col { x: 0, z: 0 }).unwrap();
    let name = |_| "group".to_owned();
    let mut titles = EnterTitles::new();
    let got = titles.on_move(&r, pos(-1, 0), pos(0, 0), &name).unwrap();
    assert_eq!((got.team, got.text.as_str(), got.color), (t, "group", None));
    assert!(titles.on_move(&r, pos(1, 1), pos(2, 2), &name).is_none());
    assert!(titles.on_move(&r, pos(0, 0), pos(-1, 0), &name).is_none());
    titles.set(&r, 2, "Home", Some(0x33aa55)).unwrap();
    let got = titles.on_move(&r, pos(-1, 0), pos(0, 0), &name).unwrap();
    assert_eq!((got.text.as_str(), got.color), ("Home", Some(0x33aa55)));
    assert_eq!(titles.set(&r, 77, "x", None), Err(ChatError::NotInTeam));
    // 领地选项三项开关。
    let f = Flags {
        no_hostile_spawn: false,
        use_item_min: Tier::Guest,
        free_join: true,
        public: false,
    };
    r.set_flags(1, f).unwrap();
    assert_eq!(r.flags(t), Some(f));
    assert!(r.hostile_spawn_allowed(pos(1, 1)));
    // 圈地界面与队伍面板。
    assert!(!claim_map_visible(true) && claim_map_visible(false));
    assert_eq!(claim_cell(&r, 1, Col { x: 0, z: 0 }), CellView::Mine);
    assert_eq!(claim_cell(&r, 9, Col { x: 0, z: 0 }), CellView::Other(t));
    assert_eq!(claim_cell(&r, 1, Col { x: 5, z: 5 }), CellView::Free);
    assert_eq!(
        team_panel(&r, 2),
        Some(TeamPanel {
            team: t,
            used: 1,
            cap: 2 * BASE_QUOTA
        })
    );
    assert_eq!(team_panel(&r, 77), None);
}

#[test]
fn boundary_quota_and_permission_tiers() {
    let (mut r, _) = team_of_two();
    assert_eq!(
        r.claim_rect(1, Col { x: 0, z: 0 }, Col { x: 15, z: 0 }),
        Ok(16)
    );
    assert!(r.can_place_boundary(1, pos(1, 1)));
    assert!(!r.can_place_boundary(9, pos(1, 1)), "圈内不能放他人界碑");
    assert!(r.can_place_boundary(9, pos(1, 5000)));
    assert_eq!(perm_actions(Tier::Member).len(), 8);
    assert_eq!(
        perm_actions(Tier::Guest),
        vec![Action::View, Action::OpenDoor, Action::UsePublicTerminal]
    );
    assert_eq!(perm_actions(Tier::Other), vec![Action::View]);
    assert_eq!(PERM_GUEST.len(), perm_actions(Tier::Guest).len());
    assert_eq!(PERM_OTHER.len(), perm_actions(Tier::Other).len());
}

#[test]
fn death_return_marks_once_and_never_teleports() {
    let mut d = DeathReturn::new();
    assert_eq!(d.set_waypoint(1), None);
    d.on_death(1, pos(10, 20));
    assert_eq!(d.relic_chest(1), Some(pos(10, 20)));
    assert_eq!(d.set_waypoint(1), Some(pos(10, 20)));
    assert_eq!(d.set_waypoint(1), None);
    d.on_death(1, pos(30, 40));
    assert_eq!(d.set_waypoint(1), Some(pos(30, 40)));
    d.on_recovered(1);
    assert_eq!(d.relic_chest(1), None);
}

#[test]
fn player_stats_accumulate_and_round_trip() {
    let mut s = PlayerStats::new();
    s.add_play_ms(1500);
    s.add_distance(12);
    s.add_kill("zombie");
    s.add_kill("zombie");
    s.add_kill("bat");
    s.add_block_placed();
    assert_eq!(
        (
            s.play_ms(),
            s.distance_blocks(),
            s.kills("zombie"),
            s.kills("none"),
            s.blocks_placed()
        ),
        (1500, 12, 2, 0, 1)
    );
    let b = s.to_bytes();
    assert_eq!(PlayerStats::from_bytes(&b).unwrap(), s);
    for i in 0..b.len() {
        assert!(PlayerStats::from_bytes(&b[..i]).is_err());
    }
    s.add_play_ms(u64::MAX);
    assert_eq!(s.play_ms(), u64::MAX);
}
