//! 变化通知的请求与回复编码，全部小端。
use anyhow::{ensure, Context, Result};
use mw_world::ChunkPos;
use tokio::io::{AsyncRead, AsyncReadExt};

const SEEN_LEN: usize = 41;
const HEAD: usize = 9;
/// 三个坐标加修订。
const CHUNK: usize = 32;

/// 客户端已知的状态。默认值表示什么都还不知道。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    /// 背包修订与是否创造；还没取过为空。
    pub inventory: Option<(u64, bool)>,
    /// 见过的最大死亡序号。
    pub death: u64,
    /// 体征文本的指纹，见 [`Seen::status_of`]。
    pub status: u64,
    /// 收到的最后一条聊天的序号。
    pub chat: u64,
    /// 上次回复里的 [`News::scenes`]；0 表示从现在算起。
    pub scenes: u64,
}

/// 哪几类和客户端已知的不一样了。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct News {
    /// 背包变了。
    pub inventory: bool,
    /// 体征、饮食变了，或有新的死亡通知。
    pub life: bool,
    /// 有新消息。
    pub chat: bool,
    /// 下次请求带上的场景游标。
    pub scenes: u64,
    /// 视距内变过的区块，和变完之后的场景修订。手上的修订不比它旧就不用再取。
    pub chunks: Vec<(ChunkPos, u64)>,
}

impl Seen {
    /// 体征文本的指纹。
    pub fn status_of(text: &str) -> u64 {
        super::fingerprint(text)
    }

    pub(super) fn encode(&self) -> [u8; SEEN_LEN] {
        let mut out = [0; SEEN_LEN];
        let (rev, creative) = self.inventory.unwrap_or_default();
        out[0] = u8::from(self.inventory.is_some()) | u8::from(creative) << 1;
        let words = [rev, self.death, self.status, self.chat, self.scenes];
        for (to, word) in out[1..].chunks_exact_mut(8).zip(words) {
            to.copy_from_slice(&word.to_le_bytes());
        }
        out
    }

    pub(super) async fn read_from(reader: &mut (impl AsyncRead + Unpin)) -> Result<Self> {
        let flags = reader.read_u8().await?;
        ensure!(matches!(flags, 0 | 1 | 3), "invalid news flags");
        let rev = reader.read_u64_le().await?;
        Ok(Self {
            inventory: (flags & 1 != 0).then_some((rev, flags & 2 != 0)),
            death: reader.read_u64_le().await?,
            status: reader.read_u64_le().await?,
            chat: reader.read_u64_le().await?,
            scenes: reader.read_u64_le().await?,
        })
    }
}

impl News {
    pub(super) fn none(scenes: u64) -> Self {
        Self {
            scenes,
            ..Self::default()
        }
    }

    /// 什么都没变。
    pub fn is_empty(&self) -> bool {
        !self.inventory && !self.life && !self.chat && self.chunks.is_empty()
    }

    pub(super) fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEAD + self.chunks.len() * CHUNK);
        out.push(u8::from(self.inventory) | u8::from(self.life) << 1 | u8::from(self.chat) << 2);
        out.extend(self.scenes.to_le_bytes());
        for (p, revision) in &self.chunks {
            for v in [p.x, p.y, p.z] {
                out.extend(i64::from(v).to_le_bytes());
            }
            out.extend(revision.to_le_bytes());
        }
        out
    }

    /// 解码并拒绝未知标志、超量和截断。
    pub(super) fn decode(bytes: &[u8]) -> Result<Self> {
        let (head, rest) = bytes.split_at_checked(HEAD).context("truncated news")?;
        ensure!(head[0] < 8, "invalid news flags");
        ensure!(
            rest.len() % CHUNK == 0 && rest.len() <= super::MAX_CHUNKS * CHUNK,
            "invalid news length"
        );
        let word = |at: &[u8]| -> Result<[u8; 8]> { Ok(at.try_into()?) };
        let mut chunks = Vec::with_capacity(rest.len() / CHUNK);
        for raw in rest.chunks_exact(CHUNK) {
            let axis = |i: usize| anyhow::Ok(i64::from_le_bytes(word(&raw[i * 8..i * 8 + 8])?));
            let pos = ChunkPos::new(
                axis(0)?.try_into()?,
                axis(1)?.try_into()?,
                axis(2)?.try_into()?,
            );
            chunks.push((pos, u64::from_le_bytes(word(&raw[24..])?)));
        }
        Ok(Self {
            inventory: head[0] & 1 != 0,
            life: head[0] & 2 != 0,
            chat: head[0] & 4 != 0,
            scenes: u64::from_le_bytes(word(&head[1..])?),
            chunks,
        })
    }

    pub(super) async fn read_from(reader: &mut (impl AsyncRead + Unpin)) -> Result<Self> {
        let mut bytes = Vec::new();
        let most = (HEAD + super::MAX_CHUNKS * CHUNK + 1) as u64;
        reader.take(most).read_to_end(&mut bytes).await?;
        Self::decode(&bytes)
    }
}
