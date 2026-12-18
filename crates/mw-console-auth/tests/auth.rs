use mw_console_auth::*;
use AuthError::*;
const DAY: u64 = 86_400_000;

#[test]
fn digest_vector() {
    let hash = TokenHash::of(&[0; 32]);
    use std::fmt::Write;
    let mut hex = String::new();
    for v in hash.0 {
        write!(hex, "{v:02x}").unwrap();
    }
    assert_eq!(
        hex,
        "66687aadf862bd776c8fc18b8e9f8e20089714856ee233b3902a591d0d5f2925"
    );
    assert_eq!(hash.short(), "66687aad");
    assert_eq!(format!("{hash:?}"), "66687aad");
}
#[test]
fn low_forty_bits() {
    for (rand, expected) in [
        (0, "22222222"),
        (31, "2222222Z"),
        ((1u64 << 40) - 1, "ZZZZZZZZ"),
        (0x08_4210_8421, "33333333"),
    ] {
        let mut codes = PairCodes::new();
        assert_eq!(codes.issue(8, rand, 100).unwrap(), expected);
        assert_eq!(codes.issue(9, rand | (1 << 52), 100), Err(CodeCollision));
        assert_eq!(codes.redeem(expected, 100), Ok(8));
    }
}
#[test]
fn redemption_boundary() {
    let mut codes = PairCodes::new();
    let first = codes.issue(7, 31, 0).unwrap();
    let second = codes.issue(7, 0, 0).unwrap();
    assert_eq!(codes.redeem("abc", 10), Err(Unknown));
    assert_eq!(codes.redeem(&first.to_ascii_lowercase(), 299999), Ok(7));
    let mut codes = PairCodes::decode(&codes.encode()).unwrap();
    assert_eq!(codes.redeem(&first, 299999), Err(CodeUsed));
    assert_eq!(codes.redeem(&second, 300000), Err(CodeExpired));
    codes.prune(300000);
    assert_eq!(codes.redeem(&second, 300000), Err(Unknown));
}
#[test]
fn open_quota() {
    let mut c = PairCodes::new();
    let key = c.issue(5, 0, 0).unwrap();
    for i in 1..=2 {
        c.issue(5, i, 1).unwrap();
    }
    assert_eq!(c.issue(5, 3, 10), Err(TooManyCodes));
    c.issue(6, 3, 10).unwrap();
    c.redeem(&key, 12).unwrap();
    c.issue(5, 4, 13).unwrap();
    c.issue(5, 5, CODE_TTL_MS + 1).unwrap();
    assert!(PairCodes::decode(&c.encode()).is_ok());
}
#[test]
fn idle_slides_and_never_rewinds() {
    let mut d = Devices::new();
    let token = &[19; 32];
    let id = d.add(1, "台式机", token, 0).unwrap();
    for day in [20, 50] {
        assert_eq!(d.authenticate(token, day * DAY), Ok((1, id)))
    }
    assert_eq!(d.authenticate(token, 0), Err(TimeWentBack));
    assert_eq!(d.authenticate(token, 80 * DAY + 1), Err(ExpiredIdle));
    assert_eq!(d.list(1)[0].last_used_ms, 50 * DAY);
}
#[test]
fn absolute_age() {
    let mut d = Devices::new();
    d.add(10, "a", &[2; 32], 0).unwrap();
    for day in 1..=180 {
        d.authenticate(&[2; 32], day * DAY).unwrap();
    }
    assert_eq!(d.authenticate(&[2; 32], MAX_AGE_MS + 1), Err(ExpiredAge));
}
#[test]
fn revoke_is_scoped() {
    let mut d = Devices::new();
    let id = d.add(1, "a", &[1; 32], 0).unwrap();
    d.add(1, "b", &[2; 32], 0).unwrap();
    d.add(2, "c", &[3; 32], 0).unwrap();
    assert_eq!(d.revoke(2, id + 1), Err(Unknown));
    d.revoke(1, id).unwrap();
    assert_eq!(d.authenticate(&[1; 32], 100), Err(Revoked));
    assert_eq!(d.add(2, "duplicate", &[1; 32], 100), Err(DuplicateToken));
    assert_eq!(d.revoke_all(1), 1);
    assert_eq!(d.revoke_all(1), 0);
    assert_eq!(d.authenticate(&[2; 32], 101), Err(Revoked));
    assert!(d.authenticate(&[3; 32], 101).is_ok());
}
#[test]
fn device_limit() {
    let mut d = Devices::new();
    assert_eq!(d.add(1, &"号".repeat(11), &[0; 32], 0), Err(NameTooLong));
    for i in 0..8 {
        d.add(1, "device", &[i; 32], 0).unwrap();
    }
    assert_eq!(d.add(1, "n", &[8; 32], 0), Err(TooManyDevices));
    d.revoke(1, 1).unwrap();
    assert_eq!(d.add(1, "n", &[8; 32], 0), Ok(9));
}
#[test]
fn restore_and_corrupt() {
    let mut d = Devices::new();
    let token = [172; 32];
    d.add(2, "便携设备", &token, 42).unwrap();
    let bytes = d.encode();
    assert!(!bytes.windows(32).any(|w| w == token));
    let mut restored = Devices::decode(&bytes).unwrap();
    assert_eq!(restored.encode(), bytes);
    assert_eq!(
        d.authenticate(&token, 100),
        restored.authenticate(&token, 100)
    );
    assert_eq!(d.list(2), restored.list(2));
    for i in 0..bytes.len() {
        let mut bad = bytes.clone();
        bad[i] ^= 1;
        assert!(Devices::decode(&bad).is_err());
        assert!(Devices::decode(&bytes[..i]).is_err());
    }
    assert!(PairCodes::decode(&bytes).is_err());
    assert!(Devices::decode(&PairCodes::new().encode()).is_err());
}
#[test]
fn expiry_survives_clock_rollback() {
    let mut codes = PairCodes::new();
    let code = codes.issue(1, 1, 0).unwrap();
    assert_eq!(codes.redeem(&code, CODE_TTL_MS), Err(CodeExpired));
    let mut copy = PairCodes::decode(&codes.encode()).unwrap();
    assert_eq!(copy.redeem(&code, CODE_TTL_MS - 1), Err(CodeExpired));
    for (limit, error) in [(IDLE_MS, ExpiredIdle), (MAX_AGE_MS, ExpiredAge)] {
        let mut devices = Devices::new();
        devices.add(1, "x", &[21; 32], 0).unwrap();
        assert_eq!(devices.authenticate(&[21; 32], limit + 1), Err(error));
        let mut copy = Devices::decode(&devices.encode()).unwrap();
        assert_eq!(copy.authenticate(&[21; 32], 100), Err(error));
    }
}
