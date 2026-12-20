//! 玩家管理（踢出/封禁/解封/白名单/显示名无授权作用）与跨传输按玩家限流集成测试。

use anyhow::Result;
use mw_network::{
    authority::{
        hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, ChatKind, CommandPerm,
        LiveClient,
    },
    identity::Identity,
    trust::Trust,
    Mode, RequestError, Server,
};
use mw_session::{OpId, PlayerId, RateConfig};
use std::fmt::Write;
use std::fs;

#[allow(dead_code)]
mod support;
use support::{create_save, POS};

const TICKET_ADMIN: [u8; 32] = [1; 32];
const TICKET_BOB: [u8; 32] = [2; 32];
const TICKET_CAROL: [u8; 32] = [3; 32];

fn setup_grants() -> Result<AuthorityGrants> {
    let grants = AuthorityGrants::new();
    let mut g = grants;
    g.grant(hash_ticket(&TICKET_ADMIN), PlayerId(7), 1, POS)?;
    g.grant(hash_ticket(&TICKET_BOB), PlayerId(8), 1, POS)?;
    g.grant(hash_ticket(&TICKET_CAROL), PlayerId(9), 1, POS)?;
    g.set_admin(PlayerId(7), true);
    g.grant_command(PlayerId(7), CommandPerm::Time);
    g.grant_command(PlayerId(8), CommandPerm::Time);
    // 故意把 Bob 的显示名设为 "admin"，验证显示名绝无授权作用。
    g.set_display_name(PlayerId(8), "admin")?;
    Ok(g)
}

#[tokio::test]
async fn admin_kick_ban_unban_whitelist_and_spoofed_display_name() -> Result<()> {
    let home = tempfile::tempdir()?;
    let save_dir = home.path().join("save");
    create_save(&save_dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let trust = Trust::Pinned(id.fingerprint());

    let grants = setup_grants()?;
    let auth = AuthorityService::open(AuthorityConfig::new(&save_dir, grants.clone()))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let addr = server.local_addr();
    let handle = tokio::spawn(server.run());

    let admin = LiveClient::new(addr, trust.clone(), TICKET_ADMIN);
    let bob = LiveClient::new(addr, trust.clone(), TICKET_BOB);
    let carol = LiveClient::new(addr, trust.clone(), TICKET_CAROL);

    // 三人上线并在名册中可见。
    admin.fetch_roster(Mode::Quic).await?;
    bob.fetch_roster(Mode::Tcp).await?;
    carol.fetch_roster(Mode::Quic).await?;
    assert_eq!(
        auth.roster()?.players,
        vec![PlayerId(7), PlayerId(8), PlayerId(9)]
    );

    // 非管理员（即使显示名为 "admin"）执行管理命令均被拒且无副作用。
    for (mode, op, cmd) in [
        (Mode::Quic, 1, "/kick 9"),
        (Mode::Tcp, 2, "/ban 9"),
        (Mode::Quic, 3, "/unban 9"),
        (Mode::Tcp, 4, "/whitelist on"),
    ] {
        assert!(
            bob.submit_server_command(mode, OpId(op), cmd)
                .await
                .is_err(),
            "spoofed display name must not grant admin for {cmd}"
        );
    }
    assert!(auth.roster()?.players.contains(&PlayerId(9)));
    assert!(!grants.is_banned(PlayerId(9)));
    assert!(!grants.whitelist_enabled());

    // 管理命令禁止用显示名替代数字 PlayerId。
    assert!(admin
        .submit_server_command(Mode::Quic, OpId(10), "/kick admin")
        .await
        .is_err());

    // 踢出 Bob：立即移出名册，双传输请求均被拒，并发出系统公告。
    admin
        .submit_server_command(Mode::Quic, OpId(11), "/kick 8 idle")
        .await?;
    assert!(!auth.roster()?.players.contains(&PlayerId(8)));
    assert!(bob.fetch_roster(Mode::Quic).await.is_err());
    assert!(bob.fetch_roster(Mode::Tcp).await.is_err());
    assert!(bob
        .send_chat(Mode::Tcp, 1, ChatKind::Say, "still here")
        .await
        .is_err());
    let (_, chat) = admin.fetch_chat(Mode::Quic, 0, 16).await?;
    assert!(chat
        .messages
        .iter()
        .any(|m| m.kind == ChatKind::System && m.text.contains("kicked player #8")));

    // 封禁 Bob：双传输与新建客户端重连均被拒绝。
    admin
        .submit_server_command(Mode::Tcp, OpId(12), "/ban 8 grief")
        .await?;
    let bob_reconn = LiveClient::new(addr, trust.clone(), TICKET_BOB);
    assert!(bob_reconn.fetch_roster(Mode::Quic).await.is_err());
    assert!(bob_reconn.fetch_roster(Mode::Tcp).await.is_err());
    assert!(bob_reconn
        .send_chat(Mode::Quic, 2, ChatKind::Say, "after ban")
        .await
        .is_err());

    // 解封 Bob：可重新在 QUIC 和 TCP 上连接。
    admin
        .submit_server_command(Mode::Quic, OpId(13), "/unban 8")
        .await?;
    bob_reconn.fetch_roster(Mode::Quic).await?;
    bob_reconn.fetch_roster(Mode::Tcp).await?;

    // 白名单开关与成员校验。
    admin
        .submit_server_command(Mode::Tcp, OpId(14), "/whitelist add 7")
        .await?;
    admin
        .submit_server_command(Mode::Tcp, OpId(15), "/whitelist add 9")
        .await?;
    admin
        .submit_server_command(Mode::Tcp, OpId(16), "/whitelist on")
        .await?;
    assert!(bob_reconn.fetch_roster(Mode::Quic).await.is_err());
    assert!(bob_reconn.fetch_roster(Mode::Tcp).await.is_err());
    carol.fetch_roster(Mode::Quic).await?;
    admin
        .submit_server_command(Mode::Quic, OpId(17), "/whitelist remove 9")
        .await?;
    assert!(carol.fetch_roster(Mode::Tcp).await.is_err());
    admin
        .submit_server_command(Mode::Quic, OpId(18), "/whitelist off")
        .await?;
    bob_reconn.fetch_roster(Mode::Tcp).await?;
    carol.fetch_roster(Mode::Quic).await?;

    handle.abort();
    Ok(())
}

#[tokio::test]
async fn per_player_rate_limit_spans_quic_and_tcp_without_affecting_others() -> Result<()> {
    let home = tempfile::tempdir()?;
    let save_dir = home.path().join("save");
    create_save(&save_dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let trust = Trust::Pinned(id.fingerprint());

    let mut cfg = AuthorityConfig::new(&save_dir, setup_grants()?);
    cfg.rate_limits = RateConfig {
        chat_max: 2,
        chat_window_ms: 10_000,
        cmd_max: 2,
        cmd_window_ms: 10_000,
    };
    let auth = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth);
    let addr = server.local_addr();
    let handle = tokio::spawn(server.run());

    let admin = LiveClient::new(addr, trust.clone(), TICKET_ADMIN);
    let bob_a = LiveClient::new(addr, trust.clone(), TICKET_BOB);
    let bob_b = LiveClient::new(addr, trust, TICKET_BOB);

    // Bob 跨 QUIC/TCP 与双连接共用同一聊天额度（2 条）。
    bob_a.send_chat(Mode::Quic, 1, ChatKind::Say, "m1").await?;
    bob_b.send_chat(Mode::Tcp, 2, ChatKind::Say, "m2").await?;
    let err_q = bob_a
        .send_chat(Mode::Quic, 3, ChatKind::Say, "m3")
        .await
        .unwrap_err();
    let err_t = bob_b
        .send_chat(Mode::Tcp, 4, ChatKind::Say, "m4")
        .await
        .unwrap_err();
    assert_eq!(RequestError::of(&err_q), Some(RequestError::Busy));
    assert_eq!(RequestError::of(&err_t), Some(RequestError::Busy));

    // 其他玩家（Admin）聊天完全不受影响。
    admin.send_chat(Mode::Quic, 1, ChatKind::Say, "ok1").await?;
    admin.send_chat(Mode::Tcp, 2, ChatKind::Say, "ok2").await?;

    // Bob 跨 QUIC/TCP 共用同一命令额度（2 条）。
    bob_a
        .submit_server_command(Mode::Quic, OpId(1), "/time query")
        .await?;
    bob_b
        .submit_server_command(Mode::Tcp, OpId(2), "/time query")
        .await?;
    let cmd_err_q = bob_a
        .submit_server_command(Mode::Quic, OpId(3), "/time query")
        .await
        .unwrap_err();
    let cmd_err_t = bob_b
        .submit_server_command(Mode::Tcp, OpId(4), "/time query")
        .await
        .unwrap_err();
    assert_eq!(RequestError::of(&cmd_err_q), Some(RequestError::Busy));
    assert_eq!(RequestError::of(&cmd_err_t), Some(RequestError::Busy));

    // Admin 命令不受影响。
    admin
        .submit_server_command(Mode::Tcp, OpId(1), "/time query")
        .await?;

    handle.abort();
    Ok(())
}

#[test]
fn access_file_supports_identity_admin_ban_and_whitelist_directives() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut tok_a = String::new();
    for b in hash_ticket(&TICKET_ADMIN) {
        write!(tok_a, "{b:02x}")?;
    }
    let mut tok_b = String::new();
    for b in hash_ticket(&TICKET_BOB) {
        write!(tok_b, "{b:02x}")?;
    }
    let path = dir.path().join("policy.access");
    fs::write(
        &path,
        format!(
            "revision 3\n{tok_a} 7 1 0 0 0\n{tok_b} 8 1 0 0 0\nname 8 admin\nadmin 7\nban 8\nwhitelist on\nwhitelist 7\n"
        ),
    )?;
    let (_, grants) = AuthorityGrants::from_access_file(&path)?;
    assert_eq!(grants.display_name(PlayerId(8)).as_deref(), Some("admin"));
    assert!(grants.is_admin(PlayerId(7)));
    assert!(!grants.is_admin(PlayerId(8)));
    assert!(grants.is_banned(PlayerId(8)));
    assert!(grants.whitelist_enabled());
    assert!(grants.authorize_any(&TICKET_ADMIN).is_some());
    assert!(grants.authorize_any(&TICKET_BOB).is_none());
    Ok(())
}
