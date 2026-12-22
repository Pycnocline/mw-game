//! 成批取区块的线上格式。一个请求带多个坐标和手里版本的摘要，回复整体压缩一次：
//! 每个整帧场景都带同一份名称表，合在一起压缩后几乎只付一次。
use crate::dimension::DimScope;
use crate::RequestError;
use anyhow::{ensure, Context, Result};
use mw_world::ChunkPos;

/// 请求标记。
pub(crate) const BATCH_REQUEST: &[u8; 4] = b"MWT1";
/// 一个请求最多带的区块数。
pub const MAX_BATCH: usize = 32;
/// 回复解压后的上限；装不下的区块按忙处理，客户端另行再要。
pub(crate) const MAX_BATCH_RAW: usize = 4 << 20;
/// 没有旧版本时填的摘要。
pub(crate) const NO_BASE: [u8; 32] = [0; 32];

/// 一项回复：场景回复字节，或这一块单独的失败原因。
pub(crate) type Item = std::result::Result<std::sync::Arc<[u8]>, RequestError>;

impl super::View {
    /// 这一版场景的摘要，成批复查时报给服务端。
    pub(crate) fn tag(&self) -> [u8; 32] {
        self.tag
    }
}

/// 拼出请求。
pub(crate) fn encode_request(
    ticket: &[u8; 32],
    scope: &DimScope,
    wanted: &[(ChunkPos, [u8; 32])],
) -> Vec<u8> {
    let mut out = BATCH_REQUEST.to_vec();
    out.extend(ticket);
    scope.encode_into(&mut out);
    out.push(wanted.len() as u8);
    for (p, base) in wanted {
        for c in [p.x, p.y, p.z] {
            out.extend(c.to_le_bytes());
        }
        out.extend(base);
    }
    out
}

/// 回复：解压后长度，然后是压缩流。每项是状态字节、长度、内容，顺序同请求。
pub(crate) fn encode_reply(items: &[Item]) -> Vec<u8> {
    let mut raw = Vec::new();
    for item in items {
        let (status, body): (u8, &[u8]) = match item {
            Ok(b) if raw.len() + b.len() <= MAX_BATCH_RAW - 5 * MAX_BATCH => {
                (RequestError::STATUS_OK, b)
            }
            Ok(_) => (RequestError::Busy.status(), &[]),
            Err(e) => (e.status(), &[]),
        };
        raw.push(status);
        raw.extend((body.len() as u32).to_le_bytes());
        raw.extend(body);
    }
    let mut out = (raw.len() as u32).to_le_bytes().to_vec();
    out.extend(miniz_oxide::deflate::compress_to_vec(&raw, 1));
    out
}

/// 解开回复，项数必须与请求一致。
pub(crate) fn decode_reply(reply: &[u8], count: usize) -> Result<Vec<Item>> {
    let (len, packed) = reply.split_at_checked(4).context("short batch reply")?;
    let len = u32::from_le_bytes(len.try_into()?) as usize;
    ensure!(len <= MAX_BATCH_RAW, "oversized batch reply");
    let raw = miniz_oxide::inflate::decompress_to_vec_with_limit(packed, len)
        .map_err(|_| anyhow::anyhow!("bad batch compression"))?;
    ensure!(raw.len() == len, "bad batch length");
    let mut rest = raw.as_slice();
    let mut items = Vec::with_capacity(count);
    for _ in 0..count {
        let (head, tail) = rest.split_at_checked(5).context("truncated batch")?;
        let size = u32::from_le_bytes(head[1..].try_into()?) as usize;
        let (body, tail) = tail.split_at_checked(size).context("truncated batch")?;
        rest = tail;
        items.push(match head[0] {
            RequestError::STATUS_OK => Ok(body.into()),
            code => Err(RequestError::from_status(code)),
        });
    }
    ensure!(rest.is_empty(), "trailing batch data");
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies_round_trip_and_reject_damage() {
        let items: Vec<Item> = vec![
            Ok(vec![7; 1000].into()),
            Err(RequestError::Busy),
            Ok(vec![].into()),
        ];
        let reply = encode_reply(&items);
        assert!(reply.len() < 100, "repeated bytes compress");
        assert_eq!(decode_reply(&reply, 3).unwrap(), items);
        assert!(decode_reply(&reply, 2).is_err());
        assert!(decode_reply(&reply[..reply.len() - 3], 3).is_err());
    }
}
