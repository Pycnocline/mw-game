//! 状态编码：版本、状态类型、确定顺序的 JSON 载荷和小端校验值。
//! 校验只检测存储损坏，身份与来源由上层验证。
use serde::{de::DeserializeOwned, Serialize};
use std::collections::BTreeMap;

const VERSION: u8 = 1;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodeError;

fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
    })
}

pub(crate) fn encode(kind: u8, value: &impl Serialize) -> Vec<u8> {
    let mut b = vec![VERSION, kind];
    serde_json::to_writer(&mut b, value).expect("状态只含可序列化的整数、枚举和列表");
    b.extend(checksum(&b).to_le_bytes());
    b
}

pub(crate) fn decode<T: DeserializeOwned>(kind: u8, b: &[u8]) -> Result<T, DecodeError> {
    let n = b.len().checked_sub(8).ok_or(DecodeError)?;
    let (body, sum) = b.split_at(n);
    let payload = body.strip_prefix(&[VERSION, kind]).ok_or(DecodeError)?;
    if checksum(body).to_le_bytes() != sum {
        return Err(DecodeError);
    }
    serde_json::from_slice(payload).map_err(|_| DecodeError)
}

pub(crate) fn sorted<K: Ord, V>(pairs: Vec<(K, V)>) -> Result<BTreeMap<K, V>, DecodeError> {
    if pairs.windows(2).any(|w| w[0].0 >= w[1].0) {
        return Err(DecodeError);
    }
    Ok(pairs.into_iter().collect())
}
