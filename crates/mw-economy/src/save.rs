//! 各账本单独加版本字节与类型标识。整数和有序集合使用规范的紧凑文本编码。
use crate::{Account, Book, DataError, Issuer, Nav, NoticeQueue, Trophies};
use serde::{de::DeserializeOwned, Serialize};

fn pack<T: Serialize>(tag: u8, value: &T) -> Vec<u8> {
    let mut bytes = vec![1, tag];
    serde_json::to_writer(&mut bytes, value).expect("账本只使用整数、文本与有序集合");
    bytes
}
fn unpack<T: DeserializeOwned + Serialize>(tag: u8, bytes: &[u8]) -> Result<T, DataError> {
    let data = bytes
        .strip_prefix(&[1, tag])
        .ok_or_else(|| DataError("不匹配的账本类型或版本".into()))?;
    let state = serde_json::from_slice(data)?;
    if pack(tag, &state) != bytes {
        return Err(DataError("重复或非规范账本数据".into()));
    }
    Ok(state)
}

macro_rules! record {
    ($ty:ty, $tag:literal, $valid:expr) => {
        impl $ty {
            pub fn encode(&self) -> Vec<u8> {
                pack($tag, self)
            }
            pub fn decode(bytes: &[u8]) -> Result<Self, DataError> {
                let state: Self = unpack($tag, bytes)?;
                if !$valid(&state) {
                    return Err(DataError("无效账本".into()));
                }
                Ok(state)
            }
        }
    };
}
record!(Account, 1, |_| true);
record!(Book, 2, Book::valid);
record!(Trophies, 3, Trophies::valid);
record!(NoticeQueue, 4, |_| true);
record!(Nav, 5, |_| true);
record!(Issuer, 6, |_| true);
