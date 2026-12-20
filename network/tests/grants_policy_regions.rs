//! 区域授权与动态访问策略叠加：封禁、踢出冷却和白名单对出生区块与 `region` 区块同样生效。

use anyhow::Result;
use mw_network::authority::{hash_ticket, AuthorityGrants};
use mw_session::PlayerId;
use mw_world::ChunkPos;
use std::fmt::Write as _;

const TICKET: [u8; 32] = [5; 32];
const SPAWN: ChunkPos = ChunkPos::new(0, 0, 0);
const FAR: ChunkPos = ChunkPos::new(3, 0, 0);

fn grants(extra: &str) -> Result<AuthorityGrants> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("access.txt");
    let mut digest = String::new();
    for b in hash_ticket(&TICKET) {
        write!(digest, "{b:02x}")?;
    }
    std::fs::write(
        &path,
        format!("revision 1\n{digest} 1 1 0 0 0\nregion 1 edit 0 0 0 4 0 0\nname 1 Alice\n{extra}"),
    )?;
    let g = AuthorityGrants::from_access_file(&path)?.1;
    // 区域区块只在主机记录的视距中心附近可见。
    g.track_position(PlayerId(1), [1.5, 1.0, 0.5]);
    Ok(g)
}

#[test]
fn policy_gates_spawn_and_region_chunks() -> Result<()> {
    let g = grants("")?;
    assert_eq!(g.display_name(PlayerId(1)).as_deref(), Some("Alice"));
    for pos in [SPAWN, FAR] {
        assert_eq!(g.authorize(&TICKET, pos), Some((PlayerId(1), 1)));
    }
    g.ban(PlayerId(1));
    for pos in [SPAWN, FAR] {
        assert_eq!(g.authorize(&TICKET, pos), None);
    }
    assert_eq!(g.authorize_any(&TICKET), None);
    g.unban(PlayerId(1));
    assert!(g.authorize(&TICKET, FAR).is_some());
    g.kick_for(PlayerId(1), std::time::Duration::from_secs(60));
    assert_eq!(g.authorize(&TICKET, FAR), None);
    Ok(())
}

#[test]
fn whitelist_gates_region_chunks() -> Result<()> {
    let g = grants("whitelist on\n")?;
    assert_eq!(g.authorize(&TICKET, FAR), None);
    g.whitelist_add(PlayerId(1));
    assert!(g.authorize(&TICKET, FAR).is_some());
    Ok(())
}

#[test]
fn display_names_must_fit_the_presence_wire_format() -> Result<()> {
    assert!(grants("name 2 a<b>\n").is_err());
    Ok(())
}
