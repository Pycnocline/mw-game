//! 领地与回家（后期）内容组玩法验收：读分片，驱动 `tools_claims_and_homes_later`。
//! 期望值由 Issue 说明列独立推导：附件 4 格、预告 30 秒、回家引导 10 秒、冷却 10 分钟、基础额度 16。

use mw_claims::tools_claims_and_homes_later::*;
use mw_claims::*;
use mw_world::{coord, BlockPos};
use std::collections::BTreeSet;

fn data_path(name: &str) -> String {
    format!("{}/../mw-content/data/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn shard_ids(text: &str) -> BTreeSet<String> {
    text.split("\"id\": \"")
        .skip(1)
        .map(|s| s[..s.find('"').unwrap()].to_owned())
        .collect()
}

fn plan_ids(text: &str, group: &str) -> BTreeSet<String> {
    let rest = &text[text.find(&format!("\"{group}\": [")).unwrap()..];
    let body = &rest[rest.find('[').unwrap() + 1..];
    body[..body.find(']').unwrap()]
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

fn read_shard() -> String {
    let p = data_path("shards/tools-claims-and-homes-later/shard.json");
    std::fs::read_to_string(p).unwrap()
}

/// 取某条目的 JSON 片段（到下一个条目 id 为止），用于断言字段。
fn entry<'a>(text: &'a str, id: &str) -> &'a str {
    let at = text.find(&format!("\"id\": \"{id}\"")).unwrap();
    let rest = &text[at + 1..];
    &rest[..rest.find("\"id\": \"base:").unwrap_or(rest.len())]
}

fn pos(x: i32, z: i32) -> BlockPos {
    BlockPos::new(coord(x), 64, coord(z))
}

#[test]
fn shard_ids_equal_plan() {
    let shard = shard_ids(&read_shard());
    let plan = std::fs::read_to_string(data_path("shard-plan.json")).unwrap();
    assert_eq!(shard, plan_ids(&plan, "tools-claims-and-homes-later"));
    assert_eq!(shard.len(), 19);
    let readme = data_path("shards/tools-claims-and-homes-later/README.md");
    assert!(std::path::Path::new(&readme).is_file());
}

#[test]
fn shard_values_match_rules() {
    let t = read_shard();
    assert!(entry(&t, "base:letter").contains(&format!("\"attachment_slots\": {LETTER_SLOTS}")));
    assert!(entry(&t, "base:ui_cleanup_notice")
        .contains(&format!("\"notice_secs\": {}", CLEANUP_NOTICE_MS / 1000)));
    let anchor = entry(&t, "base:home_anchor");
    assert!(anchor.contains(&format!("\"warmup_secs\": {}", HOME_WARMUP_MS / 1000)));
    assert!(anchor.contains(&format!("\"cooldown_secs\": {}", HOME_COOLDOWN_MS / 1000)));
    assert!(
        entry(&t, "base:claim_boundary").contains(&format!("\"base_quota_chunks\": {BASE_QUOTA}"))
    );
    assert!(entry(&t, "base:ui_home_warmup").contains("\"warmup_secs\": 10"));
    assert!(!t.contains("provisional"));
}

fn team_of_two() -> (Registry, TeamId) {
    let mut r = Registry::new();
    let t = r.create_team(1, "group").unwrap();
    r.invite(1, 2, Tier::Member).unwrap();
    r.create_team(9, "rival").unwrap();
    (r, t)
}

#[test]
fn letter_has_four_slots_and_no_free_text() {
    let a = |n| Attachment { item: 7, count: n };
    assert!(Letter::new(1, 2, 3, vec![a(1); 4]).is_ok());
    assert_eq!(
        Letter::new(1, 2, 3, vec![a(1); 5]),
        Err(MailError::TooManyAttachments)
    );
    assert_eq!(
        Letter::new(1, 2, 3, vec![a(0)]),
        Err(MailError::EmptyAttachment)
    );
    let l = Letter::new(1, 2, 3, vec![a(5)]).unwrap();
    assert_eq!((l.template, l.attachments().len()), (3, 1));
}

#[test]
fn mailbox_receives_offline_and_empties_once() {
    let (mut r, t) = team_of_two();
    r.claim(1, Col { x: 0, z: 0 }).unwrap();
    assert_eq!(r.owner_at(pos(5, 5)), Some(t));
    assert_eq!(
        Mailbox::place(&r, 2, pos(40, 40)),
        Err(MailError::NotInOwnClaim)
    );
    let mut m = Mailbox::place(&r, 2, pos(5, 5)).unwrap();
    assert_eq!(m.at(), pos(5, 5));
    let to_2 = |from| Letter::new(from, 2, 1, vec![Attachment { item: 1, count: 2 }]).unwrap();
    assert_eq!(m.deliver(&r, to_2(9)), Err(MailError::NotTeammates));
    assert_eq!(
        m.deliver(&r, Letter::new(1, 1, 1, vec![]).unwrap()),
        Err(MailError::WrongMailbox)
    );
    // 收信人从未上线也能收。
    m.deliver(&r, to_2(1)).unwrap();
    m.deliver(&r, to_2(1)).unwrap();
    assert_eq!(m.pending(), 2);
    assert_eq!(m.open().len(), 2);
    assert!(m.open().is_empty());
}

#[test]
fn lock_key_reset_and_harm() {
    let (r, _) = team_of_two();
    let mut lock = DoorLock::new(5, 1, &r);
    let key = lock.key();
    assert!(lock.can_open(1, &r, &[]));
    assert!(lock.can_open(2, &r, &[]), "同队成员免钥匙");
    assert!(!lock.can_open(9, &r, &[]));
    assert!(lock.can_open(9, &r, &[key]), "持钥匙者在领地外也能开");
    assert_eq!(lock.copy_key(&key), Some(key));
    assert_eq!(lock.reset(2), Err(LockError::NotOwner));
    let fresh = lock.reset(1).unwrap();
    assert!(!lock.can_open(9, &r, &[key]), "旧钥匙作废");
    assert_eq!(lock.copy_key(&key), None);
    assert!(lock.can_open(9, &r, &[fresh]));
    let other = DoorLock::new(6, 1, &r);
    assert!(!other.accepts(&fresh));
    for h in [Harm::Explosion, Harm::Dig, Harm::Wrench(2), Harm::Wrench(9)] {
        assert!(!lock.removed_by(h));
    }
    assert!(lock.removed_by(Harm::Wrench(1)));
}

#[test]
fn home_anchor_ten_second_warmup_and_cooldown() {
    let mut homes = Homes::new();
    let mut a = HomeAnchors::new();
    let (h1, h2) = (pos(3, 4), pos(8, 8));
    assert_eq!(a.begin(&mut homes, 1, 0), Err(HomeError::NoHome));
    a.place(&mut homes, 1, h1).unwrap();
    assert_eq!(
        a.place(&mut homes, 1, h2),
        Err(AnchorError::AlreadyPlaced { at: h1 })
    );
    a.begin(&mut homes, 1, 1000).unwrap();
    assert_eq!(a.warmup_left_secs(1, 1000), Some(10));
    assert_eq!(a.warmup_left_secs(1, 6500), Some(5));
    assert_eq!(a.poll(&mut homes, 1, 10_999), HomeEvent::None);
    // 受伤取消，无冷却。
    a.on_damage(&mut homes, 1);
    assert_eq!(a.warmup_left_secs(1, 7000), None);
    a.begin(&mut homes, 1, 20_000).unwrap();
    assert_eq!(a.poll(&mut homes, 1, 30_000), HomeEvent::Teleport(h1));
    assert_eq!(a.warmup_left_secs(1, 30_000), None);
    // 冷却 10 分钟：从引导结束算起。
    assert_eq!(
        a.begin(&mut homes, 1, 30_001),
        Err(HomeError::Cooling {
            remaining_ms: 599_999
        })
    );
    a.begin(&mut homes, 1, 630_000).unwrap();
    // 拆掉标记取消引导并不能回家。
    assert_eq!(a.remove(&mut homes, 1), Some(h1));
    assert_eq!(a.poll(&mut homes, 1, 700_000), HomeEvent::None);
    assert_eq!(a.begin(&mut homes, 1, 700_000), Err(HomeError::NoHome));
    a.place(&mut homes, 1, h2).unwrap();
    assert_eq!(a.anchor_of(1), Some(h2));
}
