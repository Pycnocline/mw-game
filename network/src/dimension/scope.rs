//! 维度作用域的规范编码：`u8 标识长度 · 标识 UTF-8 · u64 dim_epoch`，均为小端。

use anyhow::{ensure, Context, Result};
use mw_worldgen::dimension::DimensionId;
use tokio::io::{AsyncRead, AsyncReadExt};

/// 编码后的最大字节数（长度字节、255 字节标识、八字节代次）。
pub const MAX_SCOPE_BYTES: usize = 1 + 255 + 8;

/// 一个请求所属的维度，以及发出请求时客户端所处的维度代次。
///
/// 玩家每次切换维度，权威端把该玩家的代次加一。服务端丢弃低于当前代次的写请求，客户端丢弃
/// 低于当前代次的迟到回复，所以切维瞬间的旧请求既写不进新维度，旧回复也污染不了新视图。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DimScope {
    /// 请求作用的维度。
    pub dim: DimensionId,
    /// 玩家在权威端的维度代次，主维度开局为 0。
    pub epoch: u64,
}

impl DimScope {
    /// 构造作用域。
    pub fn new(dim: DimensionId, epoch: u64) -> Self {
        Self { dim, epoch }
    }

    /// 新连接的初始作用域：主维度、代次 0。
    pub fn main() -> Self {
        Self::new(DimensionId::main(), 0)
    }

    /// 追加规范编码。
    pub fn encode_into(&self, out: &mut Vec<u8>) {
        let id = self.dim.as_str().as_bytes();
        // 标识由 `DimensionId::parse` 限定为短 ASCII；超长在解码侧同样拒绝。
        out.push(u8::try_from(id.len()).unwrap_or(u8::MAX));
        out.extend_from_slice(&id[..id.len().min(255)]);
        out.extend_from_slice(&self.epoch.to_le_bytes());
    }

    /// 规范编码。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.dim.as_str().len() + 9);
        self.encode_into(&mut out);
        out
    }

    /// 从切片头部解码，返回作用域与剩余字节。
    pub fn decode_prefix(input: &[u8]) -> Result<(Self, &[u8])> {
        let (&len, rest) = input.split_first().context("truncated dimension scope")?;
        let len = usize::from(len);
        ensure!(rest.len() >= len + 8, "truncated dimension scope");
        let (id, rest) = rest.split_at(len);
        let (epoch, rest) = rest.split_at(8);
        Ok((Self::from_parts(id, epoch)?, rest))
    }

    /// 解码一段恰好等于作用域的字节，拒绝尾部多余字节。
    pub fn decode(input: &[u8]) -> Result<Self> {
        let (scope, rest) = Self::decode_prefix(input)?;
        ensure!(rest.is_empty(), "trailing dimension scope bytes");
        Ok(scope)
    }

    /// 从异步流读取一个作用域。
    pub async fn read(reader: &mut (impl AsyncRead + Unpin)) -> Result<Self> {
        let len = usize::from(reader.read_u8().await?);
        let mut id = vec![0; len];
        reader.read_exact(&mut id).await?;
        let epoch = reader.read_u64_le().await?;
        Self::from_parts(&id, &epoch.to_le_bytes())
    }

    fn from_parts(id: &[u8], epoch: &[u8]) -> Result<Self> {
        let text = std::str::from_utf8(id).context("invalid dimension id utf8")?;
        let dim = DimensionId::parse(text).map_err(|e| anyhow::anyhow!(e))?;
        Ok(Self::new(dim, u64::from_le_bytes(epoch.try_into()?)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoding_round_trips_and_rejects_damage() {
        let scope = DimScope::new(DimensionId::parse("expedition:deep_1").unwrap(), 7);
        let bytes = scope.encode();
        assert_eq!(bytes.len(), 1 + 17 + 8);
        assert_eq!(DimScope::decode(&bytes).unwrap(), scope);
        let longer = [bytes.clone(), vec![9]].concat();
        let (back, rest) = DimScope::decode_prefix(&longer).unwrap();
        assert_eq!((back, rest), (scope, &[9][..]));
        assert!(DimScope::decode(&[bytes.clone(), vec![0]].concat()).is_err());
        assert!(DimScope::decode(&bytes[..bytes.len() - 1]).is_err());
        let mut bad = bytes;
        bad[1] = b'A';
        assert!(DimScope::decode(&bad).is_err(), "标识必须是小写规范形式");
        assert!(DimScope::decode(&[]).is_err());
    }

    #[tokio::test]
    async fn async_read_matches_slice_decode() {
        let scope = DimScope::new(DimensionId::main(), u64::MAX);
        let bytes = scope.encode();
        let mut cursor = std::io::Cursor::new([bytes.clone(), vec![5]].concat());
        assert_eq!(DimScope::read(&mut cursor).await.unwrap(), scope);
        assert_eq!(cursor.position() as usize, bytes.len());
        let mut short = std::io::Cursor::new(bytes[..4].to_vec());
        assert!(DimScope::read(&mut short).await.is_err());
    }
}
