//! 成批取区块的线上格式。一个请求带多个坐标和手里版本的摘要，回复整体压缩一次。
//!
//! 整帧要靠方块与物品名称表解读。表比区块正文大几十倍，因此正文里不带，只写用的是哪一份；
//! 请求里报上已有的几份的摘要，服务端只补客户端没有的，一个会话通常只传一次。
use super::publication::Part;
use super::tables::{TableHead, Tables, MAX_KNOWN};
use super::View;
use crate::dimension::DimScope;
use crate::snapshot::Transfer;
use crate::RequestError;
use anyhow::{ensure, Context, Result};
use mw_world::{BlockRegistry, ChunkPos, IdRemap};
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncReadExt};

/// 请求标记。
pub(crate) const BATCH_REQUEST: &[u8; 4] = b"MWT2";
/// 一个请求最多带的区块数。
pub const MAX_BATCH: usize = 128;
/// 回复解压后的上限；装不下的区块按忙处理，客户端另行再要。
pub(crate) const MAX_BATCH_RAW: usize = 4 << 20;
/// 每项的状态、名称表序号和长度。
const ITEM_HEAD: usize = 6;
/// 正文多是重复的位流，这一级比最快一级小四分之一，一批仍只要几毫秒。
const LEVEL: u8 = 6;
/// 名称表段里的标记：后面跟着内容，或只有摘要。
const WITH_FRAMES: u8 = 1;

/// 一项回复：区块内容，或这一块单独的失败原因。
pub(crate) type Item = std::result::Result<Part, RequestError>;

/// 解析好的请求。
pub(crate) struct Ask {
    /// 客户端已有的名称表摘要。
    pub(crate) known: Vec<[u8; 32]>,
    /// 名称表由同时发出的另一批去取，这一批只要摘要。
    pub(crate) defer: bool,
    /// 坐标与手里版本的摘要；没有旧版本为空。
    pub(crate) wanted: Vec<(ChunkPos, Option<[u8; 32]>)>,
}

impl View {
    /// 这一版场景的摘要，成批复查时报给服务端。
    pub(crate) fn tag(&self) -> [u8; 32] {
        self.tag
    }
}

impl Ask {
    /// 拼出请求。
    pub(crate) fn encode(&self, ticket: &[u8; 32], scope: &DimScope) -> Vec<u8> {
        let mut out = BATCH_REQUEST.to_vec();
        out.extend(ticket);
        scope.encode_into(&mut out);
        out.extend([u8::from(self.defer), self.known.len() as u8]);
        out.extend(self.known.iter().flatten());
        out.push(self.wanted.len() as u8);
        for (p, base) in &self.wanted {
            for c in [p.x, p.y, p.z] {
                out.extend(c.to_le_bytes());
            }
            out.push(u8::from(base.is_some()));
            out.extend(base.iter().flatten());
        }
        out
    }

    /// 读出票据和作用域之后的部分，直到请求结束。
    pub(crate) async fn read(reader: &mut (impl AsyncRead + Unpin)) -> Result<Self> {
        let defer = reader.read_u8().await? != 0;
        let count = usize::from(reader.read_u8().await?);
        ensure!(count <= MAX_KNOWN, "too many known tables");
        let mut known = vec![[0; 32]; count];
        for digest in &mut known {
            reader.read_exact(digest).await?;
        }
        let count = usize::from(reader.read_u8().await?);
        ensure!((1..=MAX_BATCH).contains(&count), "bad batch size");
        let mut wanted = Vec::with_capacity(count);
        for _ in 0..count {
            let x = reader.read_i32_le().await?;
            let y = reader.read_i32_le().await?;
            let z = reader.read_i32_le().await?;
            let mut base = None;
            if reader.read_u8().await? != 0 {
                let mut tag = [0; 32];
                reader.read_exact(&mut tag).await?;
                base = Some(tag);
            }
            wanted.push((ChunkPos::new(x, y, z), base));
        }
        ensure!(reader.read(&mut [0]).await? == 0, "trailing request data");
        Ok(Self {
            known,
            defer,
            wanted,
        })
    }
}

/// 回复：解压后长度，然后是压缩流。先是用到的名称表，再是各项的状态、名称表序号
/// （零表示不用）、长度、内容，顺序同请求。
pub(crate) fn encode_reply(items: &[Item], known: &[[u8; 32]], defer: bool) -> Vec<u8> {
    let mut heads: Vec<&Arc<TableHead>> = Vec::new();
    let mut slots = Vec::with_capacity(items.len());
    for item in items {
        let head = item.as_ref().ok().and_then(|p| p.head.as_ref());
        slots.push(head.map_or(0, |head| {
            let at = heads.iter().position(|h| h.digest == head.digest);
            let at = at.unwrap_or_else(|| {
                heads.push(head);
                heads.len() - 1
            });
            at as u8 + 1
        }));
    }
    let mut raw = vec![heads.len() as u8];
    for head in heads {
        raw.extend(head.digest);
        if defer || known.contains(&head.digest) {
            raw.push(0);
        } else {
            raw.push(WITH_FRAMES);
            raw.extend((head.frames.len() as u32).to_le_bytes());
            raw.extend(&*head.frames);
        }
    }
    for (item, slot) in items.iter().zip(slots) {
        let (status, slot, body): (u8, u8, &[u8]) = match item {
            Ok(p) if raw.len() + p.bytes.len() <= MAX_BATCH_RAW - ITEM_HEAD * MAX_BATCH => {
                (RequestError::STATUS_OK, slot, &p.bytes)
            }
            Ok(_) => (RequestError::Busy.status(), 0, &[]),
            Err(e) => (e.status(), 0, &[]),
        };
        raw.extend([status, slot]);
        raw.extend((body.len() as u32).to_le_bytes());
        raw.extend(body);
    }
    let mut out = (raw.len() as u32).to_le_bytes().to_vec();
    out.extend(miniz_oxide::deflate::compress_to_vec(&raw, LEVEL));
    out
}

/// 解压并切开的回复，内容还没解读。
pub(crate) struct Reply {
    raw: Vec<u8>,
    /// 每份名称表的摘要，以及随回复带来的内容范围。
    pub(crate) heads: Vec<([u8; 32], Option<std::ops::Range<usize>>)>,
    items: Vec<std::result::Result<(usize, std::ops::Range<usize>), RequestError>>,
}

struct Cursor<'a>(&'a [u8], usize);

impl Cursor<'_> {
    fn take(&mut self, n: usize) -> Result<std::ops::Range<usize>> {
        let end = self.1.checked_add(n).filter(|&e| e <= self.0.len());
        let from = std::mem::replace(&mut self.1, end.context("truncated batch")?);
        Ok(from..self.1)
    }
    fn byte(&mut self) -> Result<u8> {
        Ok(self.0[self.take(1)?][0])
    }
    fn block(&mut self) -> Result<std::ops::Range<usize>> {
        let len = u32::from_le_bytes(self.0[self.take(4)?].try_into()?);
        self.take(len as usize)
    }
}

impl Reply {
    /// 项数必须与请求一致。
    pub(crate) fn open(reply: &[u8], count: usize) -> Result<Self> {
        let (len, packed) = reply.split_at_checked(4).context("short batch reply")?;
        let len = u32::from_le_bytes(len.try_into()?) as usize;
        ensure!(len <= MAX_BATCH_RAW, "oversized batch reply");
        let raw = miniz_oxide::inflate::decompress_to_vec_with_limit(packed, len)
            .map_err(|_| anyhow::anyhow!("bad batch compression"))?;
        ensure!(raw.len() == len, "bad batch length");
        let mut at = Cursor(&raw, 0);
        let mut heads = Vec::new();
        for _ in 0..at.byte()? {
            let digest = raw[at.take(32)?].try_into()?;
            let frames = (at.byte()? == WITH_FRAMES)
                .then(|| at.block())
                .transpose()?;
            heads.push((digest, frames));
        }
        let mut items = Vec::with_capacity(count);
        for _ in 0..count {
            let (status, slot) = (at.byte()?, usize::from(at.byte()?));
            let body = at.block()?;
            ensure!(slot <= heads.len(), "unknown name table");
            items.push(match status {
                RequestError::STATUS_OK => Ok((slot, body)),
                code => Err(RequestError::from_status(code)),
            });
        }
        ensure!(at.1 == raw.len(), "trailing batch data");
        Ok(Self { raw, heads, items })
    }

    pub(crate) fn bytes(&self, range: &std::ops::Range<usize>) -> &[u8] {
        &self.raw[range.clone()]
    }

    /// 逐块解读。`tables` 与 `heads` 对应；缺的那份表没取到，用它的区块按忙处理，稍后再要。
    pub(crate) fn decode(
        &self,
        wanted: &[(ChunkPos, Option<&View>)],
        tables: &[Option<Arc<Tables>>],
        blocks: &dyn BlockRegistry,
    ) -> Vec<Result<(Transfer, View)>> {
        let maps: Vec<Option<(&Tables, IdRemap)>> = tables
            .iter()
            .map(|t| t.as_deref().map(|t| (t, t.blocks.remap_to(blocks))))
            .collect();
        let one = |item: &std::result::Result<_, RequestError>, pos, base: Option<&View>| {
            let (slot, range): &(usize, _) = item.as_ref().map_err(|&e| anyhow::Error::from(e))?;
            let body = self.bytes(range);
            if let Some(slot) = slot.checked_sub(1) {
                let (tables, map) = maps[slot].as_ref().ok_or(RequestError::Busy)?;
                return super::decode::decode_body(body, pos, (tables, map), blocks);
            }
            if body.is_empty() {
                let same = base.context("missing base")?;
                return Ok((Transfer::Unchanged, same.clone()));
            }
            super::decode::decode(body, pos, base, blocks, None)
        };
        self.items
            .iter()
            .zip(wanted)
            .map(|(item, &(pos, base))| one(item, pos, base))
            .collect()
    }
}

#[cfg(test)]
mod tests;
