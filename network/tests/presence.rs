//! 两个独立加密会话的可见集合。客户端仅发送位姿，身份和名称来自授权表。
mod support;
use anyhow::Result;
use mw_network::{
    authority::{
        hash_ticket, AuthorityConfig, AuthorityService, LiveClient, PlayerMove, PlayerPose,
        VisiblePlayer,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_session::PlayerId;
use support::{create_save, make_grants, POS, TICKET};

fn update(lease: u64, sequence: u64, pose: PlayerPose) -> PlayerMove {
    PlayerMove {
        lease,
        sequence,
        pose: Some(pose),
    }
}

#[tokio::test]
async fn two_players_turn_move_leave_and_rejoin_across_transports() -> Result<()> {
    let home = tempfile::tempdir()?;
    let save = home.path().join("save");
    create_save(&save)?;
    let mut grants = make_grants()?;
    let ticket_b = [19; 32];
    grants.grant(hash_ticket(&ticket_b), PlayerId(8), 1, POS)?;
    for id in [7, 8] {
        grants.set_display_name(PlayerId(id), "林间")?;
    }
    assert!(grants.set_display_name(PlayerId(8), "bad\nname").is_err());
    let auth = AuthorityService::open(AuthorityConfig::new(save, grants))?;
    let identity = Identity::load_or_create(&home.path().join("id"))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &identity)
        .await?
        .with_authority(auth.clone());
    let addr = server.local_addr();
    let handle = tokio::spawn(server.run());
    let client = |ticket| LiveClient::new(addr, Trust::Pinned(identity.fingerprint()), ticket);
    let (a, b) = (client(TICKET), client(ticket_b));
    let open = PlayerMove::default();
    assert!(client([11; 32])
        .update_presence(Mode::Quic, open)
        .await
        .is_err());
    let (_, spawn_a) = a.update_presence(Mode::Tcp, open).await?;
    assert_eq!(spawn_a.pose.feet, [0.5, 1., 0.5]);
    let (_, spawn_b) = b.update_presence(Mode::Quic, open).await?;
    let (la, lb) = (spawn_a.lease, spawn_b.lease);
    assert!(b.update_presence(Mode::Tcp, open).await.is_err());
    let pose_a = PlayerPose {
        yaw: 1.2,
        pitch: -0.8,
        ..spawn_a.pose
    };
    let pose_b = PlayerPose {
        feet: [1.5, 1., 0.5],
        yaw: 3.1,
        pitch: 0.25,
        aboard: None,
        lift: None,
        crouching: false,
    };
    assert!(a
        .update_presence(Mode::Tcp, update(la, 1, pose_a))
        .await?
        .1
        .players
        .is_empty());
    let (_, snap_b) = b.update_presence(Mode::Quic, update(lb, 1, pose_b)).await?;
    assert_eq!(snap_b.pose, pose_b);
    assert_eq!(
        snap_b.players,
        [VisiblePlayer {
            id: 7,
            name: "林间".into(),
            pose: pose_a
        }]
    );
    let (_, snap_a) = a.update_presence(Mode::Tcp, update(la, 2, pose_a)).await?;
    assert_eq!(
        snap_a.players,
        [VisiblePlayer {
            id: 8,
            name: "林间".into(),
            pose: pose_b
        }]
    );
    // 同号跨传输重发不消耗额外预算。不同载荷、旧序号、冒用他人租约均拒绝。
    assert_eq!(
        a.update_presence(Mode::Quic, update(la, 2, pose_a))
            .await?
            .1,
        snap_a
    );
    assert!(a
        .update_presence(Mode::Quic, update(la, 2, pose_b))
        .await
        .is_err());
    assert!(a
        .update_presence(Mode::Quic, update(la, 1, pose_a))
        .await
        .is_err());
    assert!(b
        .update_presence(Mode::Quic, update(la, 3, pose_a))
        .await
        .is_err());
    for (i, feet) in [[10., 1., 0.5], [-0.5, 1., 0.5], [0.5, 0., 0.5]]
        .into_iter()
        .enumerate()
    {
        let proposed = PlayerPose { feet, ..pose_a };
        let (_, reply) = a
            .update_presence(Mode::Quic, update(la, 3 + i as u64, proposed))
            .await?;
        assert_eq!(reply.pose, pose_a, "越速、未授权区块、实心格须纠正");
    }
    let leave = PlayerMove {
        lease: lb,
        sequence: 2,
        pose: None,
    };
    b.update_presence(Mode::Tcp, leave).await?;
    assert!(a
        .update_presence(Mode::Tcp, update(la, 6, pose_a))
        .await?
        .1
        .players
        .is_empty());
    let b2 = client(ticket_b);
    let (_, spawn) = b2.update_presence(Mode::Tcp, open).await?;
    b2.update_presence(Mode::Tcp, update(spawn.lease, 1, pose_b))
        .await?;
    assert!(b.update_presence(Mode::Quic, leave).await.is_err());
    assert_eq!(
        a.update_presence(Mode::Quic, update(la, 7, pose_a))
            .await?
            .1
            .players,
        snap_a.players
    );
    handle.abort();
    Ok(())
}
