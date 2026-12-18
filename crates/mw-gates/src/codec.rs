//! 小端、首字节版本 1。长度逐项按剩余输入核对，避免按不可信长度分配。
pub(crate) type Result<T> = std::result::Result<T, &'static str>;

pub(crate) struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    pub fn new(b: &'a [u8]) -> Result<Self> {
        b.strip_prefix(&[1]).map(Self).ok_or("不支持的存档版本")
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (part, tail) = self.0.split_at_checked(n).ok_or("存档截断")?;
        self.0 = tail;
        Ok(part)
    }
    pub fn byte(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    pub fn flag(&mut self) -> Result<bool> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err("布尔值无效"),
        }
    }
    pub fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().map_err(|_| "整数截断")?,
        ))
    }
    pub fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().map_err(|_| "整数截断")?,
        ))
    }
    pub fn u128(&mut self) -> Result<u128> {
        Ok(u128::from_le_bytes(
            self.take(16)?.try_into().map_err(|_| "整数截断")?,
        ))
    }
    pub fn string(&mut self) -> Result<String> {
        let n = usize::try_from(self.u64()?).map_err(|_| "字符串过长")?;
        std::str::from_utf8(self.take(n)?)
            .map(str::to_owned)
            .map_err(|_| "文字编码无效")
    }
    pub fn end(self) -> Result<()> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err("存档尾部有多余数据")
        }
    }
}
pub(crate) fn put_string(b: &mut Vec<u8>, s: &str) {
    b.extend((s.len() as u64).to_le_bytes());
    b.extend(s.as_bytes());
}
