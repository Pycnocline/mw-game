//! 聊天广播与服务端斜杠命令通道的双传输（QUIC + TCP）集成测试。

use anyhow::Result;
use mw_network::{
    authority::{
        hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, ChatKind, CommandPerm,
        LiveClient, ServerCommandOutcome, MAX_CHAT_BYTES,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server, Transport,
};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockId, ChunkPos, LocalPos};
use std::fmt::Write;
use std::fs;

#[allow(dead_code)]
mod support;
use support::{create_save, stored_count, POS};

const TICKET_A: [u8; 32] = [11; 32];
const TICKET_B: [u8; 32] = [22; 32];

fn two_player_grants(grant_b_all: bool) -> Result<AuthorityGrants> {
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET_A), PlayerId(7), 1, POS)?;
    grants.grant(hash_ticket(&TICKET_B), PlayerId(8), 1, POS)?;
    if grant_b_all {
        grants.grant_commands(
            PlayerId(8),
            [
                CommandPerm::SetBlock,
                CommandPerm::Give,
                CommandPerm::Tp,
                CommandPerm::Time,
                CommandPerm::Weather,
            ],
        );
    }
    Ok(grants)
}

#[tokio::test]
async fn chat_broadcast_dedup_and_validation_across_quic_and_tcp() -> Result<()> {
    let home = tempfile::tempdir()?;
    let save_dir = home.path().join("save");
    create_save(&save_dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let trust = Trust::Pinned(id.fingerprint());

    let auth = AuthorityService::open(AuthorityConfig::new(&save_dir, two_player_grants(false)?))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth);
    let addr = server.local_addr();
    let handle = tokio::spawn(server.run());

    let alice = LiveClient::new(addr, trust.clone(), TICKET_A);
    let bob = LiveClient::new(addr, trust, TICKET_B);

    // 双端互相看到聊天（QUIC 发送 -> TCP 拉取，TCP 发送 -> QUIC 拉取）。
    let (t1, ack1) = alice
        .send_chat(Mode::Quic, 1, ChatKind::Say, "你好，Bob")
        .await?;
    assert_eq!(t1, Transport::Quic);
    assert_eq!(
        (ack1.seq, ack1.sender, ack1.duplicate),
        (1, PlayerId(7), false)
    );

    let (t2, ack2) = bob
        .send_chat(Mode::Tcp, 1, ChatKind::Action, "挥了挥手")
        .await?;
    assert_eq!(t2, Transport::Tcp);
    assert_eq!(
        (ack2.seq, ack2.sender, ack2.duplicate),
        (2, PlayerId(8), false)
    );

    let (_, bob_batch) = bob.fetch_chat(Mode::Tcp, 0, 16).await?;
    assert_eq!(bob_batch.latest_seq, 2);
    assert!(!bob_batch.truncated);
    assert_eq!(bob_batch.messages.len(), 2);
    assert_eq!(bob_batch.messages[0].text, "你好，Bob");
    assert_eq!(bob_batch.messages[1].text, "挥了挥手");
    assert_eq!(bob_batch.messages[1].kind, ChatKind::Action);

    let (_, alice_batch) = alice.fetch_chat(Mode::Quic, 0, 16).await?;
    assert_eq!(alice_batch, bob_batch);

    // 同玩家同 msg_id 跨传输重发：幂等去重，返回原序号且不重复广播。
    let (_, dup_ack) = alice
        .send_chat(Mode::Tcp, 1, ChatKind::Say, "你好，Bob")
        .await?;
    assert_eq!(dup_ack.seq, 1);
    assert!(dup_ack.duplicate);
    let (_, after_dup) = bob.fetch_chat(Mode::Quic, 2, 16).await?;
    assert!(after_dup.messages.is_empty());
    assert_eq!(after_dup.latest_seq, 2);

    // 同玩家同 msg_id 异载荷必须被拒绝。
    assert!(alice
        .send_chat(Mode::Quic, 1, ChatKind::Say, "tampered")
        .await
        .is_err());

    // 非法输入：空白、控制字符、超长、伪造系统消息均拒绝。
    assert!(alice
        .send_chat(Mode::Tcp, 2, ChatKind::Say, "   ")
        .await
        .is_err());
    assert!(alice
        .send_chat(Mode::Tcp, 3, ChatKind::Say, "bad\nline")
        .await
        .is_err());
    let too_long = "x".repeat(MAX_CHAT_BYTES + 1);
    assert!(alice
        .send_chat(Mode::Quic, 4, ChatKind::Say, &too_long)
        .await
        .is_err());
    assert!(alice
        .send_chat(Mode::Quic, 5, ChatKind::System, "fake")
        .await
        .is_err());

    handle.abort();
    Ok(())
}

#[tokio::test]
async fn server_commands_enforce_least_privilege_and_idempotency() -> Result<()> {
    let home = tempfile::tempdir()?;
    let save_dir = home.path().join("save");
    let blocks = create_save(&save_dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let trust = Trust::Pinned(id.fingerprint());

    let auth = AuthorityService::open(AuthorityConfig::new(&save_dir, two_player_grants(true)?))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let addr = server.local_addr();
    let handle = tokio::spawn(server.run());

    let alice = LiveClient::new(addr, trust.clone(), TICKET_A);
    let bob = LiveClient::new(addr, trust, TICKET_B);

    // 默认拒绝：未获授权的 Alice 在 QUIC 与 TCP 上均被拒且无任何副作用。
    for (mode, op, line) in [
        (Mode::Quic, 1, "/setblock 2 3 4 base:stone"),
        (Mode::Tcp, 2, "/give base:stone 4"),
        (Mode::Quic, 3, "/tp 10 20 30"),
        (Mode::Tcp, 4, "/time set noon"),
        (Mode::Quic, 5, "/weather rain"),
    ] {
        assert!(
            alice
                .submit_server_command(mode, OpId(op), line)
                .await
                .is_err(),
            "alice must be denied {line}"
        );
    }
    assert_eq!(auth.placements()?, 0);

    // 已授权的 Bob 通过 QUIC 执行 /setblock，再经 TCP 用同一 OpId 重放，仅执行一次。
    let (t1, r1) = bob
        .submit_server_command(Mode::Quic, OpId(10), "/setblock 2 3 4 base:stone")
        .await?;
    assert_eq!(t1, Transport::Quic);
    assert_eq!(r1.outcome, ServerCommandOutcome::Applied);
    assert_eq!(r1.chunk, Some(POS));
    assert_eq!(auth.placements()?, 1);

    let (t2, r1_dup) = bob
        .submit_server_command(Mode::Tcp, OpId(10), "/setblock 2 3 4 base:stone")
        .await?;
    assert_eq!(t2, Transport::Tcp);
    assert_eq!(r1_dup, r1);
    assert_eq!(auth.placements()?, 1);

    // 同 OpId 异载荷必须拒绝。
    assert!(bob
        .submit_server_command(Mode::Tcp, OpId(10), "/setblock 2 3 4 base:sand")
        .await
        .is_err());
    assert_eq!(auth.placements()?, 1);

    // 验证权威区块确实发生变化。
    let (_, _, scene) = alice
        .fetch_scene(Mode::Tcp, OpId(1), POS, None, &blocks, None)
        .await?;
    assert_eq!(scene.scene().chunk.get(LocalPos::new(2, 3, 4)), BlockId(1));

    // 无区块权限的目标即使有 SetBlock 命令权限也必须拒绝。
    assert!(bob
        .submit_server_command(Mode::Quic, OpId(11), "/setblock 32 0 0 base:stone")
        .await
        .is_err());
    assert_eq!(auth.placements()?, 1);

    // 其他受控命令：/give 真正发放且幂等，/tp /time /weather 返回 Applied。
    let (_, g1) = bob
        .submit_server_command(Mode::Quic, OpId(12), "/give base:stone 4")
        .await?;
    assert_eq!(g1.outcome, ServerCommandOutcome::Applied);
    let (_, g1_dup) = bob
        .submit_server_command(Mode::Tcp, OpId(12), "/give base:stone 4")
        .await?;
    assert_eq!(g1_dup, g1);
    // 重放不重复发放：存档里的分片只有 4 个。
    auth.save_at_boundary(&save_dir)?;
    assert_eq!(stored_count(&save_dir, &blocks, 8, "base:stone")?, 4);
    assert!(bob
        .submit_server_command(Mode::Quic, OpId(16), "/give base:no_such_item 1")
        .await
        .is_err());

    let (_, lease) = bob.update_presence(Mode::Tcp, Default::default()).await?;
    let pose = mw_network::authority::PlayerMove {
        lease: lease.lease,
        sequence: 1,
        pose: Some(lease.pose),
    };
    bob.update_presence(Mode::Tcp, pose).await?;
    assert!(bob
        .submit_server_command(Mode::Tcp, OpId(13), "/tp 10 20 30")
        .await
        .is_err());
    let (_, tp) = bob
        .submit_server_command(Mode::Tcp, OpId(13), "/tp 10 4 5")
        .await?;
    assert_eq!(tp.outcome, ServerCommandOutcome::Applied);

    let (_, tm) = bob
        .submit_server_command(Mode::Quic, OpId(14), "/time set noon")
        .await?;
    assert!(tm.message.contains("12.00"), "{tm:?}");

    let (_, wt) = bob
        .submit_server_command(Mode::Tcp, OpId(15), "/weather rain")
        .await?;
    assert!(wt.message.contains("rain"), "{wt:?}");

    // 普通 MWC1 PlaceBlock 与 MWX1 使用同一 OpId(10) 互不干扰。放置消耗背包物品，
    // 触达以传送后的权威位置为准，所以先备一块沙并放在落点旁。
    bob.submit_server_command(Mode::Tcp, OpId(17), "/give base:sand 1")
        .await?;
    let (_, mwc) = bob
        .submit_command(
            Mode::Quic,
            OpId(10),
            &mw_network::authority::AuthorityCommand::PlaceBlock {
                pos: [11, 4, 5],
                block: "base:sand".into(),
            },
        )
        .await?;
    assert_eq!(mwc.placements, 2);

    handle.abort();
    Ok(())
}

#[test]
fn access_file_stays_backward_compatible_and_parses_allow_directive() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut tok = String::new();
    for b in hash_ticket(&TICKET_A) {
        write!(tok, "{b:02x}")?;
    }
    let legacy = dir.path().join("legacy.access");
    fs::write(&legacy, format!("revision 1\n{tok} 7 1 0 0 0\n"))?;
    let (rev, grants) = AuthorityGrants::from_access_file(&legacy)?;
    assert_eq!(rev, 1);
    assert!(grants.allowed_commands(PlayerId(7)).is_empty());
    assert!(grants
        .authorize(&TICKET_A, ChunkPos::new(0, 0, 0))
        .is_some());

    let extended = dir.path().join("ext.access");
    fs::write(
        &extended,
        format!("revision 2\n{tok} 7 1 0 0 0\nallow 7 setblock,time\n"),
    )?;
    let (rev2, grants2) = AuthorityGrants::from_access_file(&extended)?;
    assert_eq!(rev2, 2);
    assert!(grants2.has_command(PlayerId(7), CommandPerm::SetBlock));
    assert!(grants2.has_command(PlayerId(7), CommandPerm::Time));
    assert!(!grants2.has_command(PlayerId(7), CommandPerm::Give));

    let bad = dir.path().join("bad.access");
    fs::write(
        &bad,
        format!("revision 1\n{tok} 7 1 0 0 0\nallow 7 nonexistent\n"),
    )?;
    assert!(AuthorityGrants::from_access_file(&bad).is_err());
    Ok(())
}
