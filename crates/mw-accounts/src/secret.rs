//! 密码慢哈希、随机数与凭证摘要。

use aws_lc_rs::{digest, pbkdf2, rand};
use std::num::NonZeroU32;

const ALGORITHM: pbkdf2::Algorithm = pbkdf2::PBKDF2_HMAC_SHA256;

pub(crate) fn random<const N: usize>() -> Option<[u8; N]> {
    let mut out = [0; N];
    rand::fill(&mut out).ok()?;
    Some(out)
}

pub(crate) fn hash(iterations: NonZeroU32, salt: &[u8; 16], password: &str) -> [u8; 32] {
    let mut out = [0; 32];
    pbkdf2::derive(ALGORITHM, iterations, salt, password.as_bytes(), &mut out);
    out
}

pub(crate) fn matches(
    iterations: NonZeroU32,
    salt: &[u8; 16],
    password: &str,
    expected: &[u8; 32],
) -> bool {
    pbkdf2::verify(ALGORITHM, iterations, salt, password.as_bytes(), expected).is_ok()
}

pub(crate) fn token_digest(token: &[u8; 32]) -> [u8; 32] {
    let mut out = [0; 32];
    out.copy_from_slice(digest::digest(&digest::SHA256, token).as_ref());
    out
}
