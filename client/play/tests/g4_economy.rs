//! 精英奖励袋（单机）：战斗包发出精英倒下通知，经济包收到后签发并开袋，账本随存档写出。
//! 用一个测试包代替“精英击倒”这一步（单机没有可指定词缀的刷怪入口），其余走真实派发与存档。

#![cfg(feature = "combat")]

mod arena_kit;

use mw_play::{
    combat_pack, economy_pack, GameplayPack, InteractionOutcome, Mode, PackConfig, PackContext,
    PackEvent, Survival, VoxelGame, MOB_WANDERER_KIND,
};
use mw_player::FrameInput;
use mw_runtime::Residency;
use mw_stream::StreamConfig;

/// 玩家右键任意生物时，当作精英（两个词缀）倒下，发出通知后放行。
struct EliteEmitter;

impl GameplayPack for EliteEmitter {
    fn id(&self) -> &'static str {
        "test-elite-emitter"
    }

    fn on_use_actor(&mut self, actor_id: u64, ctx: &mut PackContext<'_>) -> InteractionOutcome {
        let Some(rec) = ctx.actors.record(actor_id) else {
            return InteractionOutcome::Ignored;
        };
        let [x, y, z] = rec.pose.pos_mm.map(|v| i64::from(v).div_euclid(1_000));
        ctx.emit(PackEvent::EliteKilled {
            actor_id,
            affixes: 2,
            pos: mw_world::BlockPos::new(x as i32, y as i32, z as i32),
            dist: 0,
        });
        InteractionOutcome::Consumed
    }
}

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn frames(g: &mut VoxelGame, n: usize, input: &FrameInput, dt: f32) {
    for _ in 0..n {
        g.frame(input, dt);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn elite_kill_event_reaches_the_economy_ledger_and_the_save() {
    let dir = std::env::temp_dir().join(format!("mw-play-economy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut g = VoxelGame::open_with_packs(
        &Default::default(),
        Some(dir.clone()),
        303,
        cfg(),
        Default::default(),
        PackConfig::with_packs(vec![Box::new(EliteEmitter), combat_pack(), economy_pack()]),
    )
    .unwrap();
    frames(&mut g, 180, &FrameInput::default(), 0.016);
    arena_kit::flatten(&mut g);
    let eye = g.player().camera().eye;
    let feet = g.player().body.pos;
    let ahead = eye + g.player().look.direction() * 3.0;
    let pos = [
        (ahead.x * 1_000.0) as i32,
        (feet.y * 1_000.0) as i32,
        (ahead.z * 1_000.0) as i32,
    ];
    let id = g
        .spawn_actor_kind(MOB_WANDERER_KIND, pos, Some(Residency::Ephemeral))
        .expect("mob registered");
    // 先让生物落地，再按它此刻的位置瞄准胸口。
    frames(&mut g, 5, &FrameInput::default(), 0.016);
    let rec = g.actor_record(id).unwrap();
    let aim = glam::Vec3::new(
        rec.pose.pos_mm[0] as f32 / 1_000.0,
        rec.pose.pos_mm[1] as f32 / 1_000.0 + 0.9,
        rec.pose.pos_mm[2] as f32 / 1_000.0,
    );
    let dir_vec = (aim - g.player().camera().eye).normalize();
    g.player_mut().look.yaw = dir_vec.x.atan2(-dir_vec.z);
    g.player_mut().look.pitch = dir_vec.y.clamp(-1.0, 1.0).asin();
    let swing = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    let mut cat = mw_items::Catalog::default();
    mw_sandbox::append_items(&mut cat).unwrap();
    let items = cat.build().unwrap().0;
    let mut inv = mw_items::PlayerInv::new();
    for (input, dt) in [(&swing, 0.016), (&FrameInput::default(), 0.45)] {
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        g.frame_with(input, dt, &mut s);
    }
    g.save().unwrap();
    drop(g);

    // 账本域已写出，且同一只怪的签发键已记入：再结算同一只怪不会再发袋。
    let mut store = mw_save::DirStore::open_readonly(&dir, &mw_world::Registry::new()).unwrap();
    assert!(store
        .domain_file_name(mw_mod_economy::host::ECONOMY_STATE_DOMAIN)
        .is_some());
    let bytes =
        mw_save::StateStore::read_state(&mut store, mw_mod_economy::host::ECONOMY_STATE_DOMAIN)
            .unwrap()
            .unwrap();
    let mut ledger = mw_mod_economy::host::EconomyHost::open(303, Some(&bytes)).unwrap();
    assert!(ledger
        .elite_kill(1_000_000, (id, 1), (2, 0))
        .unwrap()
        .is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
