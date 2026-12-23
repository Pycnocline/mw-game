use mw_combat::*;
use mw_coord::{coord, Coord};

#[test]
fn guards_use_a_closed_sphere_and_extend_their_deadline() {
    let table = MobTable::from_json(MOBS_JSON).unwrap();
    let moss = "base:specialty_frost_moss";
    let elk = "base:fauna_snow_elk";
    let links = &table.guard_links;
    assert_eq!(AngerBoard::warning(links, moss), Some(elk));
    assert_eq!(AngerBoard::warning(links, "ordinary"), None);
    let creatures = [
        (4, elk, [15, 0, 0]),
        (2, elk, [0, -15, 0]),
        (3, elk, [0, 0, -15]),
        (1, elk, [0, 0, 16]),
        (5, elk, [0, 0, 17]),
        (6, elk, [1, 16, 0]),
        (7, "other", [1, 0, 0]),
        (8, elk, [Coord::MIN; 3]),
    ];
    let mut board = AngerBoard::new();
    assert_eq!(
        board.on_dig(links, moss, [0; 3], &creatures, 100),
        [1, 2, 3, 4]
    );
    assert!(board.is_hostile(1, 60099));
    assert!(!board.is_hostile(1, 60100));
    let mut reload = AngerBoard::decode(&board.encode()).unwrap();
    for b in [&mut board, &mut reload] {
        b.on_dig(links, moss, [0; 3], &creatures, 1500);
        assert!(b.is_hostile(1, 60100));
        assert!(!b.is_hostile(1, 61500));
    }
    assert_eq!(board, reload);
}

fn target(id: u64, x: i32) -> Target {
    Target {
        id,
        pos: [coord(x), 0, 0],
        hostile: true,
    }
}

#[test]
fn shots_are_half_open_and_energy_limited() {
    let mut tower = Turret::new(1, 2000);
    assert_eq!(tower.charge(3000), 2000);
    let targets = [target(1, 10)];
    let mut exact = tower.clone();
    assert_eq!(exact.tick(3000, [0; 3], &targets).len(), 3);
    assert_eq!(exact.tick(1, [0; 3], &targets)[0].at_ms, 0);
    let shots = tower.tick(3001, [0; 3], &targets);
    assert_eq!(
        shots.iter().map(|s| s.at_ms).collect::<Vec<_>>(),
        [0, 1000, 2000, 3000]
    );
    assert_eq!(shots.iter().map(|s| s.damage).sum::<u32>(), 24);
    assert_eq!(tower.energy(), 1200);
    assert_eq!(tower.tick(6000, [0; 3], &targets).len(), 6);
    assert_eq!(tower.status(), TurretStatus::NoPower);
    assert_eq!(tower.status().warning(), Some("守卫塔缺电"));
    let mut big = Turret::new(2, 2000);
    big.charge(2000);
    let shots = big.tick(6000, [0; 3], &[target(9, 24)]);
    assert_eq!(shots.len(), 5);
    assert!(shots.iter().all(|s| s.damage == 10 && s.energy == 400));
    assert_eq!(big.energy(), 0);
}
#[test]
fn targeting_skips_neutrals_and_breaks_ties_by_id() {
    let mut tower = Turret::new(1, 2000);
    tower.charge(2000);
    let neutral = Target {
        hostile: false,
        ..target(1, 1)
    };
    assert!(tower
        .tick(1000, [0; 3], &[neutral, target(4, 17)])
        .is_empty());
    assert_eq!(
        tower.tick(1, [0; 3], &[neutral, target(4, 16)])[0].target,
        4
    );
    assert_eq!(
        tower.tick(1000, [0; 3], &[target(4, 11), target(3, 7), target(2, -7)])[0].target,
        2
    );
    assert!(tower
        .tick(1000, [coord(i32::MAX); 3], &[target(7, i32::MIN)])
        .is_empty());
}
#[test]
fn one_millisecond_slices_and_reload_match_one_tick() {
    let mut tower = Turret::new(1, 2000);
    tower.charge(2000);
    let mut split = tower.clone();
    let mut all = vec![];
    let targets = [target(2, 16)];
    for t in 0..3001 {
        for mut shot in split.tick(1, [0; 3], &targets) {
            shot.at_ms += t;
            all.push(shot);
        }
        if t % 113 == 0 {
            split = Turret::decode(&split.encode()).unwrap();
        }
    }
    assert_eq!(all, tower.tick(3001, [0; 3], &targets));
    assert_eq!(split, tower);
    let bytes = tower.encode();
    for i in 0..bytes.len() {
        assert!(Turret::decode(&bytes[..i]).is_err());
    }
}
#[test]
fn hound_requires_consecutive_feedings_and_recovers() {
    let mut h = Hound::default();
    for item in ["base:fat", "base:fat", "other", "base:fat", "base:fat"] {
        assert!(!h.feed(item));
    }
    let mut back = Hound::decode(&h.encode()).unwrap();
    for x in [&mut h, &mut back] {
        assert!(x.feed("base:fat"));
        assert_eq!(x.alert([0; 3], &[[8, 0, 0], [0, 0, -4]]), Some([0, 0, -4]));
        assert_eq!(x.alert([0; 3], &[[8, 1, 0]]), None);
        x.knock_down(200);
        assert!(x.is_down(60199));
        assert_eq!(x.alert_at([0; 3], &[[8, 0, 0]], 60199), None);
    }
    let back = Hound::decode(&h.encode()).unwrap();
    assert_eq!(h, back);
    assert!(!back.is_down(60200));
    assert_eq!(back.alert_at([0; 3], &[[8, 0, 0]], 60200), Some([8, 0, 0]));
}
