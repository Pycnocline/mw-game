//! 极限触达距离挖掘端到端测试：准星选中近面在 5m 内、中心超过 5m 的方块后应能挖掉。

mod actions_kit;

use actions_kit::Rig;
use glam::Vec3;
use mw_play::Mode;
use mw_player::FrameInput;
use mw_world::AIR;

#[test]
fn mining_succeeds_when_near_face_is_within_reach_and_center_is_beyond() {
    let mut rig = Rig::new(Mode::Survival);
    let dirt = rig.block("base:dirt");
    let eye_y = rig.floor.y as f32 + 1.0 + mw_player::PlayerConfig::default().eye_height;
    let target = rig.floor.offset([5, 2, 0]);
    rig.game.set_block(target, dirt).unwrap();
    // 眼位 x = floor.x + 0.2，目标近面 x = floor.x + 5.0（距 4.8 <= 5.0），
    // 方块中心 x = floor.x + 5.5（距 5.3 > 5.0）。
    rig.game.player_mut().body.can_fly = true;
    rig.game.player_mut().body.flying = true;
    rig.game.player_mut().teleport(Vec3::new(
        rig.floor.x as f32 + 0.2,
        eye_y - mw_player::PlayerConfig::default().eye_height,
        target.z as f32 + 0.5,
    ));
    rig.game.player_mut().look.yaw = std::f32::consts::FRAC_PI_2;
    rig.game.player_mut().look.pitch = 0.0;

    let mut frame_hit = None;
    let mut s = mw_play::Survival {
        inv: &mut rig.inv,
        items: &rig.items,
        mode: Mode::Survival,
    };
    for _ in 0..4 {
        let out = rig.game.frame_with(&FrameInput::default(), 0.016, &mut s);
        frame_hit = out.target;
    }
    let hit = frame_hit.expect("准星应当命中极限距离方块");
    assert_eq!(hit.cell.to_array(), [target.x, target.y, target.z]);

    let attack = FrameInput {
        attack_held: true,
        ..FrameInput::default()
    };
    for _ in 0..600 {
        rig.game.frame_with(&attack, 0.016, &mut s);
        if rig.game.block(target) == Some(AIR) {
            break;
        }
    }
    assert_eq!(
        rig.game.block(target),
        Some(AIR),
        "被框选的极限距离方块在按住挖掘完成后应当被破坏"
    );
}
