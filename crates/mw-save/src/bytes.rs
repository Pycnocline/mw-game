//! 小型字节读写器：小端整数、字符串、定长前缀的字节串，以及按方块坐标排列的条目。
//!
//! 给想把自己的状态存进 [`crate::StateStore`] 的包用，免得各写一套编码。
//! 读不下去（越界、长度不符）一律返回 `Err`，不会 panic。

use mw_world::BlockPos;

/// 往字节串里追加。
#[derive(Default)]
pub struct Writer {
    buf: Vec<u8>,
}

impl Writer {
    /// 空的写入器。
    pub fn new() -> Self {
        Self::default()
    }
    /// 追加一个字节。
    pub fn u8(&mut self, v: u8) -> &mut Self {
        self.buf.push(v);
        self
    }
    /// 追加 4 字节小端无符号整数。
    pub fn u32(&mut self, v: u32) -> &mut Self {
        self.buf.extend_from_slice(&v.to_le_bytes());
        self
    }
    /// 追加 8 字节小端无符号整数。
    pub fn u64(&mut self, v: u64) -> &mut Self {
        self.buf.extend_from_slice(&v.to_le_bytes());
        self
    }
    /// 追加 4 字节小端有符号整数。
    pub fn i32(&mut self, v: i32) -> &mut Self {
        self.buf.extend_from_slice(&v.to_le_bytes());
        self
    }
    /// 追加 `u32` 长度前缀和字节串本身。
    pub fn bytes(&mut self, v: &[u8]) -> &mut Self {
        self.u32(v.len() as u32);
        self.buf.extend_from_slice(v);
        self
    }
    /// 追加 UTF-8 字符串，格式与 [`Writer::bytes`] 相同。
    pub fn str(&mut self, v: &str) -> &mut Self {
        self.bytes(v.as_bytes())
    }
    /// 追加方块坐标，依次为 x、y、z，格式见 [`mw_coord::put`]。
    pub fn pos(&mut self, p: BlockPos) -> &mut Self {
        self.coords([p.x, p.y, p.z])
    }
    /// 追加三根轴的世界坐标，格式同 [`Writer::pos`]；给不用 `BlockPos` 的包。
    pub fn coords(&mut self, p: [mw_coord::Coord; 3]) -> &mut Self {
        mw_coord::put3(&mut self.buf, p);
        self
    }
    /// 追加一根轴的世界坐标，格式见 [`mw_coord::put`]。
    pub fn coord(&mut self, v: mw_coord::Coord) -> &mut Self {
        mw_coord::put(&mut self.buf, v);
        self
    }
    /// 取走已写的字节。
    pub fn finish(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.buf)
    }
}

/// 从字节串里依次读。
pub struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    /// 从字节串开头开始读。
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { rest: bytes }
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.rest.len() < n {
            return Err("数据提前结束".into());
        }
        let (head, tail) = self.rest.split_at(n);
        self.rest = tail;
        Ok(head)
    }
    /// 读一个字节；数据不足返回 `Err`。
    pub fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    /// 读 4 字节小端无符号整数；数据不足返回 `Err`。
    pub fn u32(&mut self) -> Result<u32, String> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    /// 读 8 字节小端无符号整数；数据不足返回 `Err`。
    pub fn u64(&mut self) -> Result<u64, String> {
        let b = self.take(8)?;
        Ok(u64::from_le_bytes(b.try_into().map_err(|_| "长度不符")?))
    }
    /// 读 4 字节小端有符号整数；数据不足返回 `Err`。
    pub fn i32(&mut self) -> Result<i32, String> {
        Ok(self.u32()? as i32)
    }
    /// 读长度前缀的字节串，返回借用的切片；长度超出剩余数据返回 `Err`。
    pub fn bytes(&mut self) -> Result<&'a [u8], String> {
        let n = self.u32()? as usize;
        self.take(n)
    }
    /// 读长度前缀的字符串；不是合法 UTF-8 返回 `Err`。
    pub fn str(&mut self) -> Result<&'a str, String> {
        std::str::from_utf8(self.bytes()?).map_err(|_| "字符串不是 UTF-8".to_string())
    }
    /// 读 [`Writer::pos`] 写的方块坐标；数据不足返回 `Err`。
    pub fn pos(&mut self) -> Result<BlockPos, String> {
        let [x, y, z] = self.coords()?;
        Ok(BlockPos::new(x, y, z))
    }
    /// 读 [`Writer::coords`] 写的三根轴坐标；数据不足返回 `Err`。
    pub fn coords(&mut self) -> Result<[mw_coord::Coord; 3], String> {
        mw_coord::take3(&mut self.rest).map_err(|e| e.to_string())
    }
    /// 读 [`Writer::coord`] 写的一根轴坐标；数据不足返回 `Err`。
    pub fn coord(&mut self) -> Result<mw_coord::Coord, String> {
        mw_coord::take(&mut self.rest).map_err(|e| e.to_string())
    }
    /// 读完了没有。
    pub fn is_empty(&self) -> bool {
        self.rest.is_empty()
    }
}

/// 每个方块位置一段数据（如每台机器一段），按坐标升序写成一个字节串。
pub fn encode_entries(entries: &[(BlockPos, Vec<u8>)]) -> Vec<u8> {
    let mut sorted: Vec<&(BlockPos, Vec<u8>)> = entries.iter().collect();
    sorted.sort_by_key(|(p, _)| (p.x, p.y, p.z));
    let mut w = Writer::new();
    w.u32(sorted.len() as u32);
    for (p, data) in sorted {
        w.pos(*p).bytes(data);
    }
    w.finish()
}

/// [`encode_entries`] 的逆。多余的尾部字节视为损坏。
pub fn decode_entries(bytes: &[u8]) -> Result<Vec<(BlockPos, Vec<u8>)>, String> {
    let mut r = Reader::new(bytes);
    let n = r.u32()?;
    let mut out = Vec::new();
    for _ in 0..n {
        let p = r.pos()?;
        out.push((p, r.bytes()?.to_vec()));
    }
    if !r.is_empty() {
        return Err("条目之后还有多余的字节".into());
    }
    Ok(out)
}
