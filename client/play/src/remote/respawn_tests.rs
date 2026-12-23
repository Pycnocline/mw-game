//! 联机死亡到重生的流程：通知死亡、冻结输入、按键只发一条、回执后复活并按服务端位置入场。

use super::tests::remote;
use super::RemoteCmd;
use glam::DVec3;
use mw_player::FrameInput;

#[test]
fn death_to_respawn_flow_sends_once_and_revives_on_ack() {
    let mut game = remote();
    game.apply_remote_spawn([2.5, 16., 3.5]);
    assert!(!game.vitals_view().dead);
    assert!(!game.request_remote_respawn(), "活着时按键不被用掉");

    game.remote_death(None, mw_vitals::DamageSource::Lava);
    assert!(game.vitals_view().dead, "死亡画面与单机同一个标记");
    assert!(game.request_remote_respawn());
    assert!(game.request_remote_respawn(), "等回执时重复按键不再发");
    assert_eq!(game.remote_use_cmds(), vec![RemoteCmd::Respawn]);

    // 被拒后还是死着，可以再按一次。
    game.remote_respawn_refused();
    assert!(game.vitals_view().dead);
    assert!(game.request_remote_respawn());
    assert_eq!(game.remote_use_cmds(), vec![RemoteCmd::Respawn]);

    // 回执后活过来；随后的入场位置把本机玩家放到服务端给的落点。
    game.remote_respawned();
    game.apply_remote_spawn([8.5, 20., -3.5]);
    assert!(!game.vitals_view().dead);
    assert_eq!(game.player.body.pos, DVec3::new(8.5, 20., -3.5));
    assert!(!game.request_remote_respawn());
}

#[test]
fn input_is_gated_while_dead() {
    let mut game = remote();
    game.remote_death(None, mw_vitals::DamageSource::Lava);
    let input = FrameInput {
        attack_held: true,
        mouse_delta: glam::Vec2::new(3., 4.),
        ..Default::default()
    };
    let gated = game.gate_input(input);
    assert!(!gated.attack_held);
    assert_eq!(gated.mouse_delta, glam::Vec2::new(3., 4.));
}
