//! 稳定键槽位的字节编码：箱子 v3 存档与暂存差量共用。整数均为小端。
//!
//! 槽位 = 物品键文本；空键即空槽。非空时再写数量 u32、数据项数 u32，
//! 各项按键升序写“键文本、值长度 u32、原始字节”。任何字段超限都报错，不截断。

use crate::Slot;
use mw_runtime::action::ResKey;

pub(crate) fn len(n: usize) -> Result<[u8; 4], String> {
    Ok(u32::try_from(n)
        .map_err(|_| format!("长度 {n} 超出存档上限"))?
        .to_le_bytes())
}

pub(crate) fn text(out: &mut Vec<u8>, value: &str, field: &str) -> Result<(), String> {
    let size = u16::try_from(value.len())
        .map_err(|_| format!("{field} 长 {} 字节，最多 65535 字节", value.len()))?;
    out.extend(size.to_le_bytes());
    out.extend(value.as_bytes());
    Ok(())
}

pub(crate) fn slot(out: &mut Vec<u8>, slot: &Slot) -> Result<(), String> {
    let Some((key, count)) = slot else {
        return text(out, "", "空槽");
    };
    if key.item.is_empty() {
        return Err("物品键为空".into());
    }
    if *count == 0 {
        return Err("物品数量无效".into());
    }
    text(out, &key.item, "物品键")?;
    out.extend(count.to_le_bytes());
    out.extend(len(key.data.len())?);
    for (k, v) in &key.data {
        text(out, k, "数据键")?;
        out.extend(len(v.len())?);
        out.extend(v);
    }
    Ok(())
}

pub(crate) struct Reader<'a>(pub &'a [u8]);

impl<'a> Reader<'a> {
    pub fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let (bytes, rest) = self.0.split_at_checked(n).ok_or("存档被截断")?;
        self.0 = rest;
        Ok(bytes)
    }
    pub fn word(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    pub fn time(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    pub fn pos(&mut self) -> Result<[i32; 3], String> {
        Ok([
            self.word()? as i32,
            self.word()? as i32,
            self.word()? as i32,
        ])
    }
    pub fn text(&mut self) -> Result<&'a str, String> {
        let n = u16::from_le_bytes(self.take(2)?.try_into().unwrap());
        std::str::from_utf8(self.take(n.into())?).map_err(|_| "文本不是有效 UTF-8".into())
    }
    pub fn slot(&mut self) -> Result<Slot, String> {
        let key = self.text()?;
        if key.is_empty() {
            return Ok(None);
        }
        let count = self.word()?;
        if count == 0 {
            return Err("非空槽的数量不能为零".into());
        }
        let n = self.word()? as usize;
        if n > self.0.len() / 6 {
            return Err("数据项计数超出剩余长度".into());
        }
        let mut data: Vec<(String, Vec<u8>)> = Vec::with_capacity(n);
        for _ in 0..n {
            let k = self.text()?;
            if data.last().is_some_and(|(last, _)| last.as_str() >= k) {
                return Err("数据键重复或乱序".into());
            }
            let bytes = self.word()? as usize;
            data.push((k.to_owned(), self.take(bytes)?.to_vec()));
        }
        Ok(Some((ResKey::new(key, data), count)))
    }
    pub fn finish(self) -> Result<(), String> {
        if !self.0.is_empty() {
            return Err("存档末尾有多余字节".into());
        }
        Ok(())
    }
}
