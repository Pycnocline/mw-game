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
