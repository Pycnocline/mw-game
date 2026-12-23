use super::Sfx;
use mw_audio::{Backend, Play, Sound, SoundTable};
use mw_play::{DamageSource, VoxelGame};
use mw_player::{FrameInput, MoveInput};
use mw_stream::StreamConfig;
use mw_world::BlockPos;
use std::{cell::RefCell, rc::Rc};

struct Log(Rc<RefCell<Vec<Play>>>);

impl Backend for Log {
    fn play(&mut self, p: &Play) {
        self.0.borrow_mut().push(p.clone());
    }
}

fn rig() -> (VoxelGame, Sfx, Rc<RefCell<Vec<Play>>>) {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let log = Rc::new(RefCell::new(Vec::new()));
    let sfx = Sfx::new(SoundTable::default(), Box::new(Log(log.clone())));
    (VoxelGame::new(7, cfg).unwrap(), sfx, log)
}

fn settle(g: &mut VoxelGame) {
    for _ in 0..4000 {
        g.frame(&FrameInput::default(), 1. / 60.);
        let p = g.player().body.pos;
        let below = BlockPos::new(
            p.x.floor() as i32,
            p.y.floor() as i32 - 1,
            p.z.floor() as i32,
        );
        if g.player().body.on_ground && g.block(below).is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
}

fn has(log: &Rc<RefCell<Vec<Play>>>, f: impl Fn(Sound) -> bool) -> bool {
    log.borrow().iter().filter_map(|p| p.sound).any(f)
}

#[test]
fn walking_makes_footsteps_and_damage_makes_hurt_and_death() {
    let (mut g, mut sfx, log) = rig();
    settle(&mut g);
    let walk = FrameInput {
        movement: MoveInput {
            forward: 1.0,
            ..Default::default()
        },
        ..FrameInput::default()
    };
    for _ in 0..240 {
        let out = g.frame(&walk, 1. / 60.);
        sfx.update(&g, &out, 1. / 60.);
    }
    assert!(has(&log, |s| matches!(s, Sound::Step(_))), "走路该有脚步声");

    g.apply_damage(DamageSource::Turret, 3);
    let out = g.frame(&FrameInput::default(), 1. / 60.);
    sfx.update(&g, &out, 1. / 60.);
    assert!(has(&log, |s| s == Sound::Hurt));

    g.apply_damage(DamageSource::Command, 999);
    let out = g.frame(&FrameInput::default(), 1. / 60.);
    sfx.update(&g, &out, 1. / 60.);
    assert!(has(&log, |s| s == Sound::Death));
}

#[test]
fn standing_still_is_silent() {
    let (mut g, mut sfx, log) = rig();
    settle(&mut g);
    for _ in 0..240 {
        let out = g.frame(&FrameInput::default(), 1. / 60.);
        sfx.update(&g, &out, 1. / 60.);
    }
    log.borrow_mut().clear();
    for _ in 0..120 {
        let out = g.frame(&FrameInput::default(), 1. / 60.);
        sfx.update(&g, &out, 1. / 60.);
    }
    assert!(
        log.borrow().is_empty(),
        "{:?}",
        log.borrow()
            .iter()
            .map(|p| p.key.clone())
            .collect::<Vec<_>>()
    );
}

#[test]
fn open_without_a_sound_card_or_pack_still_works() {
    // 测试机没有声卡：接不上就退回不出声，不能 panic。
    std::env::set_var("MW_MUTE", "1");
    let mut sfx = Sfx::open(None);
    sfx.mixer.tick(100);
    let pack = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs/default");
    let sfx = Sfx::open(Some(pack));
    assert!(
        sfx.mixer_has_sound("step.stone"),
        "默认包的 sounds.txt 能读到"
    );
}

#[test]
fn breaking_vehicle_block_plays_wood_dig_and_break_at_world_pos() {
    use mw_audio::Surface;
    use mw_world::BlockRegistry;
    let dir = std::env::temp_dir().join(format!("mw-sfx-vehicle-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cfg = StreamConfig {
        radius_h: 3,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(Some(dir.clone()), 2026, cfg).unwrap();
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut sfx = Sfx::new(SoundTable::default(), Box::new(Log(log.clone())));
    let dt = 1.0 / 60.0;
    let floor = 180;
    let idle = FrameInput::default();
    g.player_mut().body.can_fly = true;
    g.player_mut().body.flying = true;
    g.player_mut()
        .teleport(glam::Vec3::new(0.5, floor as f32 + 1.0, 0.5));
    for _ in 0..500 {
        g.frame(&idle, dt);
        if g.block(BlockPos::new(0, floor, 10)).is_some()
            && g.block(BlockPos::new(0, floor, 0)).is_some()
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let stone = g.registry().lookup("base:stone").unwrap();
    for x in -20..20 {
        for z in -20..20 {
            g.set_block(BlockPos::new(x, floor, z), stone);
        }
    }
    let at = BlockPos::new(0, floor + 1, 10);
    let core = g.build_vehicle("car", at).unwrap();
    let key = g.launch_vehicle(core).unwrap();
    g.player_mut().body.flying = false;
    g.player_mut().body.can_fly = false;
    for _ in 0..20 {
        g.frame(&idle, dt);
    }

    let pose = g.vehicle_pose(key).unwrap();
    let world_of = |p: [f64; 3]| glam::Vec3::from(pose.point_out(p).map(|v| v as f32));
    let planks = g.registry().lookup("base:planks").unwrap();
    let target = (0..=4)
        .flat_map(|x| (-4..=4).map(move |z| [x, 0, z]))
        .find(|&[x, y, z]| g.space_block(key, BlockPos::new(x, y, z)) == Some(planks))
        .expect("车辆应有木板");
    let beside = world_of([target[0] as f64 + 3.0, 0.0, target[2] as f64 + 0.5]);
    g.player_mut()
        .teleport(glam::Vec3::new(beside.x, floor as f32 + 1.0, beside.z));
    for _ in 0..10 {
        g.frame(&idle, dt);
    }
    let center = world_of([
        target[0] as f64 + 0.5,
        target[1] as f64 + 0.5,
        target[2] as f64 + 0.5,
    ]);
    let way = (center - g.player().camera().eye.as_vec3()).normalize();
    g.player_mut().look.yaw = way.x.atan2(-way.z);
    g.player_mut().look.pitch = way.y.asin();
    log.borrow_mut().clear();

    // 放置阶段：选快捷栏第 4 格（base:log，木质）放在载具旁边，应发出带三维坐标的 Place(Wood)。
    g.player_mut().hotbar.select(4);
    let place = FrameInput {
        use_pressed: true,
        use_held: true,
        ..idle
    };
    let out = g.frame(&place, dt);
    sfx.update(&g, &out, dt);
    let place_play = log
        .borrow()
        .iter()
        .find(|p| p.sound == Some(Sound::Place(Surface::Wood)))
        .cloned()
        .expect("在载具上放置木头应播放木质放置音效");
    let place_at = place_play.at.expect("放置音效须带三维声源位置");
    assert!(
        (glam::Vec3::from_array(place_at) - center).length() < 1.8,
        "放置声源应位于载具方块主世界位置附近: at={place_at:?}, center={center:?}"
    );
    log.borrow_mut().clear();

    // 挖掘阶段：应触发 Wood 的 Dig 音效，位置靠近主世界木板中心。
    let dig = FrameInput {
        attack_held: true,
        ..idle
    };
    for _ in 0..4 {
        let out = g.frame(&dig, dt);
        sfx.update(&g, &out, dt);
    }
    assert!(
        has(&log, |s| s == Sound::Dig(Surface::Wood)),
        "挖掘载具木板应播放木质挖掘音效"
    );

    // 创造瞬破（重置为默认材质 Stone 的新 Sfx，证明直接由 SpaceBlockCue 解析出 Wood）。
    let mut sfx = Sfx::new(SoundTable::default(), Box::new(Log(log.clone())));
    log.borrow_mut().clear();
    let instant = FrameInput {
        attack_held: true,
        creative_break: true,
        ..idle
    };
    let out = g.frame(&instant, dt);
    sfx.update(&g, &out, dt);
    let break_play = log
        .borrow()
        .iter()
        .find(|p| p.sound == Some(Sound::Break(Surface::Wood)))
        .cloned()
        .expect("瞬破载具木板应播放木质破坏音效");
    let at = break_play.at.expect("破坏音效须带三维声源位置");
    let dist = (glam::Vec3::from_array(at) - center).length();
    assert!(
        dist < 1.5,
        "声源应位于载具方块主世界位置附近: at={at:?}, center={center:?}"
    );
    drop(g);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn swimming_plays_splash_swim_exit_and_drown_cues() {
    let (mut g, mut sfx, log) = rig();
    settle(&mut g);
    let out = g.frame(&FrameInput::default(), 1. / 60.);
    sfx.update(&g, &out, 1. / 60.);
    log.borrow_mut().clear();

    // 入水 + 划水。
    let mut at = g.player().body.pos;
    g.player_mut().body.in_liquid = true;
    g.player_mut().body.head_in_liquid = true;
    g.player_mut().body.head_in_lava = false;
    let mut enter_out = out;
    enter_out.fx_events.push(mw_play::FxEvent::WaterEnter {
        at: at.as_vec3().to_array(),
        speed: 1.0,
    });
    sfx.update(&g, &enter_out, 1. / 60.);
    assert!(has(&log, |s| s == Sound::Splash));

    at.z -= 2.5;
    g.player_mut().body.pos = at;
    enter_out.fx_events.clear();
    sfx.update(&g, &enter_out, 1. / 60.);
    assert!(has(&log, |s| s == Sound::Swim));

    // 水下缺氧受伤 -> 呛水音效。
    let mut drown_out = enter_out;
    drown_out.vitals.air_ms = 0;
    drown_out.fx_events.push(mw_play::FxEvent::Hurt {
        at: at.as_vec3().to_array(),
    });
    sfx.update(&g, &drown_out, 1. / 60.);
    assert!(has(&log, |s| s == Sound::Drown));

    // 出水 -> 出水水花声。
    g.player_mut().body.in_liquid = false;
    g.player_mut().body.head_in_liquid = false;
    drown_out.fx_events.clear();
    sfx.update(&g, &drown_out, 1. / 60.);
    assert!(has(&log, |s| s == Sound::SplashOut));
}
