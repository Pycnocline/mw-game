//! 敌怪的行动只由游戏时间决定：同一段时间按不同帧率走，位置、扣血和战斗状态都一样。

#![cfg(feature = "combat")]

use mw_items::{Catalog, ItemRegistry, ItemStack, PlayerInv};
use mw_play::{combat_pack, Mode, PackConfig, Survival, VoxelGame, IRON_SWORD, MOB_WANDERER_KIND};
use mw_player::FrameInput;
use mw_runtime::Residency;
use mw_stream::StreamConfig;
use std::collections::BTreeMap;
use std::time::Duration;

const SPAN_MS: u64 = 3_000;

/// 生存模式的一局。创造模式的玩家不会被追。
struct Play {
    g: VoxelGame,
    inv: PlayerInv,
    items: ItemRegistry,
}

impl Play {
    fn frame(&mut self, input: &FrameInput, dt: f32) {
        let mut s = Survival {
            inv: &mut self.inv,
            items: &self.items,
            mode: Mode::Survival,
        };
        self.g.frame_with(input, dt, &mut s);
    }
}

struct Run {
    states: BTreeMap<String, Vec<u8>>,
    health: u32,
    /// 画面上相邻两帧之间挪得最远的一次，和从头到尾挪了多远（米）。
    widest: f32,
    walked: f32,
}

fn spawn(g: &mut VoxelGame, at: glam::Vec3) -> u64 {
    let mm = at.to_array().map(|v| (v * 1_000.) as i32);
    g.spawn_actor_kind(MOB_WANDERER_KIND, mm, Some(Residency::Persistent))
        .expect("敌怪种类已登记")
}

/// 开一局，打出第一击结束新手保护，再放一只敌怪在斜前方。到这里各种帧率走的都一样。
fn open() -> (Play, u64) {
    let stream = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let packs = PackConfig::with_packs(vec![combat_pack()]);
    let mut g = VoxelGame::open_with_packs(
        &Default::default(),
        None,
        303,
        stream,
        Default::default(),
        packs,
    )
    .unwrap();
    for _ in 0..180 {
        g.frame(&FrameInput::default(), 0.);
        std::thread::sleep(Duration::from_millis(2));
    }
    for _ in 0..40 {
        g.frame(&FrameInput::default(), 0.05);
    }
    // 近处放一只，对准它打一下。
    let feet = g.player().body.pos;
    let ahead = g.player().look.direction().with_y(0.).normalize();
    let near = feet.as_vec3() + ahead * 2.;
    spawn(&mut g, near);
    let to = (near + glam::Vec3::Y * 0.9 - g.player().camera().eye.as_vec3()).normalize();
    g.player_mut().look.yaw = to.x.atan2(-to.z);
    g.player_mut().look.pitch = to.y.asin();
    let mut inv = PlayerInv::new();
    let mut catalog = Catalog::default();
    mw_sandbox::append_items(&mut catalog).unwrap();
    mw_play::combat_pack().register_items(&mut catalog).unwrap();
    let items = catalog.build().unwrap().0;
    let sword = items.id(IRON_SWORD).unwrap();
    inv.inv.set(0, Some(ItemStack::new(sword, 1)));
    let mut play = Play { g, inv, items };
    for attack_held in [true, false] {
        let input = FrameInput {
            attack_held,
            ..FrameInput::default()
        };
        play.frame(&input, 0.05);
    }
    // 斜着追，两个轴上的取整都要经过。
    let id = spawn(&mut play.g, feet.as_vec3() + glam::Vec3::new(7.3, 0., 4.1));
    (play, id)
}

fn run(fps: u64) -> Run {
    let (mut play, id) = open();
    let shown = |g: &VoxelGame| {
        let all = g.actor_instances(1.);
        let me = all.iter().find(|a| a.id == id).expect("敌怪还在");
        glam::Vec3::from(me.pos)
    };
    let start = play.g.global_time_ms();
    let begin = shown(&play.g);
    let (mut before, mut widest, mut done) = (begin, 0f32, Duration::ZERO);
    for n in 1..=SPAN_MS * fps / 1_000 {
        let delta = Duration::from_nanos(n * 1_000_000_000 / fps) - done;
        // 向上取一个最小单位，累计不会差一毫秒。
        let dt = f32::from_bits(delta.as_secs_f32().to_bits() + 1);
        done += Duration::from_secs_f32(dt);
        play.frame(&FrameInput::default(), dt);
        let now = shown(&play.g);
        widest = widest.max((now - before).with_y(0.).length());
        before = now;
    }
    assert_eq!(play.g.global_time_ms() - start, SPAN_MS);
    Run {
        states: play.g.state_domains().expect("取得状态"),
        health: play.g.vitals_view().health,
        widest,
        walked: (before - begin).with_y(0.).length(),
    }
}

#[test]
fn mobs_walk_and_hit_the_same_at_any_frame_rate() {
    let slow = run(20);
    assert!(slow.walked > 4., "敌怪没有追过来：{} 米", slow.walked);
    for fps in [60, 144] {
        let fast = run(fps);
        for (name, bytes) in &slow.states {
            assert!(
                fast.states.get(name) == Some(bytes),
                "{fps} 帧时 {name} 不同"
            );
        }
        assert_eq!(fast.health, slow.health, "{fps} 帧");
        // 每秒 2.2 米。台账每 50 毫秒跳一次（11 厘米），画面不能跟着跳。
        let even = 2.2 / fps as f32;
        assert!(
            fast.widest < even * 1.6,
            "{fps} 帧时画面一帧挪了 {} 米，匀速只该 {even} 米",
            fast.widest
        );
    }
}
