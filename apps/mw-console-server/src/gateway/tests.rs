use super::*;

fn gw() -> Gateway {
    Gateway::open(None).unwrap()
}

#[test]
fn pair_then_authenticate() {
    let g = gw();
    let code = g.issue_code(7, 1000).unwrap();
    let p = g.pair(&code, "phone", 2000).unwrap();
    assert_eq!(p.account, 7);
    assert_eq!(p.token.len(), 64);
    assert_eq!(g.authenticate(&p.token, 3000), Ok((7, p.device)));
}

#[test]
fn code_is_single_use_and_expires() {
    let g = gw();
    let code = g.issue_code(7, 0).unwrap();
    g.pair(&code, "a", 10).unwrap();
    assert_eq!(
        g.pair(&code, "b", 20),
        Err(GatewayError::Auth(AuthError::CodeUsed))
    );
    let old = g.issue_code(7, 0).unwrap();
    assert_eq!(
        g.pair(&old, "c", 400_000),
        Err(GatewayError::Auth(AuthError::CodeExpired))
    );
}

#[test]
fn bad_tokens_and_revoked_devices_fail() {
    let g = gw();
    assert!(g.authenticate("zz", 0).is_err());
    assert!(g.authenticate(&"0".repeat(64), 0).is_err());
    let p = g.pair(&g.issue_code(1, 0).unwrap(), "x", 1).unwrap();
    g.revoke(1, p.device).unwrap();
    assert_eq!(
        g.authenticate(&p.token, 2),
        Err(GatewayError::Auth(AuthError::Revoked))
    );
}

#[test]
fn pairing_attempts_are_limited() {
    let g = gw();
    let mut limited = false;
    for _ in 0..8 {
        if let Err(GatewayError::RateLimited(_)) = g.pair("AAAAAAAA", "x", 0) {
            limited = true;
        }
    }
    assert!(limited);
}

#[test]
fn reads_are_limited_per_device() {
    let g = gw();
    let p = g.pair(&g.issue_code(1, 0).unwrap(), "x", 1).unwrap();
    let mut n = 0;
    while g.authenticate(&p.token, 2).is_ok() {
        n += 1;
        assert!(n <= READ_BURST);
    }
    assert_eq!(n, READ_BURST);
}

#[test]
fn state_survives_restart() {
    let dir = std::env::temp_dir().join(format!("mw-console-gw-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let p = {
        let g = Gateway::open(Some(dir.clone())).unwrap();
        g.pair(&g.issue_code(5, 0).unwrap(), "x", 1).unwrap()
    };
    let g = Gateway::open(Some(dir.clone())).unwrap();
    assert_eq!(g.authenticate(&p.token, 5), Ok((5, p.device)));
    let _ = std::fs::remove_dir_all(&dir);
}
