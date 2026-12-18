//! 版本、记录类型、紧凑 JSON 和校验值。校验值只检查传输或存储损坏。
use crate::{Digest, Evaluator, Gate, Notifier, QuietHours};
use serde::{de::DeserializeOwned, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    Header,
    Corrupt,
    Invalid,
}

fn checksum(bytes: &[u8]) -> [u8; 8] {
    bytes
        .iter()
        .fold(0xcbf2_9ce4_8422_2325u64, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
        })
        .to_le_bytes()
}
fn pack<T: Serialize>(tag: u8, v: &T) -> Vec<u8> {
    let mut bytes = vec![1, tag];
    serde_json::to_writer(&mut bytes, v).expect("有序键值对及基本字段可以编码");
    bytes.extend(checksum(&bytes));
    bytes
}
fn unpack<T: Serialize + DeserializeOwned>(tag: u8, bytes: &[u8]) -> Result<T, DecodeError> {
    let (payload, check) = bytes.split_at(bytes.len().saturating_sub(8));
    let data = payload.strip_prefix(&[1, tag]).ok_or(DecodeError::Header)?;
    if checksum(payload) != check {
        return Err(DecodeError::Corrupt);
    }
    let v = serde_json::from_slice(data).map_err(|_| DecodeError::Invalid)?;
    if pack(tag, &v) != bytes {
        return Err(DecodeError::Invalid);
    }
    Ok(v)
}

macro_rules! record {
    ($t:ty,$tag:literal,$check:expr) => {
        impl $t {
            pub fn encode(&self) -> Vec<u8> {
                pack($tag, self)
            }
            pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
                let state: Self = unpack($tag, bytes)?;
                if !$check(&state) {
                    return Err(DecodeError::Invalid);
                }
                Ok(state)
            }
        }
    };
}
record!(Evaluator, 1, Evaluator::valid);
record!(Notifier, 2, Notifier::valid);
record!(Gate, 3, Gate::valid);
record!(QuietHours, 4, |_| true);
record!(Digest, 5, |d: &Digest| d.items.len() <= 20);

pub(crate) mod pairs {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::BTreeMap;
    pub fn serialize<K: Serialize, V: Serialize, S: Serializer>(
        map: &BTreeMap<K, V>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        s.collect_seq(map)
    }
    pub fn deserialize<
        'de,
        K: Deserialize<'de> + Ord,
        V: Deserialize<'de>,
        D: Deserializer<'de>,
    >(
        d: D,
    ) -> Result<BTreeMap<K, V>, D::Error> {
        Ok(Vec::<(K, V)>::deserialize(d)?.into_iter().collect())
    }
}
