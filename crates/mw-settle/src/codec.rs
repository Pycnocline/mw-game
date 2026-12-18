use serde::{de::DeserializeOwned, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    Version,
    Invalid,
}

pub(super) fn encode<T: Serialize>(tag: u8, value: &T) -> Vec<u8> {
    let mut out = vec![1, tag];
    // Only finite, strongly typed integer records and sequences are written.
    serde_json::to_writer(&mut out, value).expect("writing fixed records into a vector");
    out
}

pub(super) fn decode<T: DeserializeOwned>(tag: u8, bytes: &[u8]) -> Result<T, DecodeError> {
    let [version, kind, payload @ ..] = bytes else {
        return Err(DecodeError::Invalid);
    };
    if *version != 1 {
        return Err(DecodeError::Version);
    }
    if *kind != tag {
        return Err(DecodeError::Invalid);
    }
    serde_json::from_slice(payload).map_err(|_| DecodeError::Invalid)
}
