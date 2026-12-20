//! 稳定键与暂存差量共用的字节编码。整数与浮点均为小端，文本为 u16 长度加 UTF-8。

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

pub(crate) fn floats(out: &mut Vec<u8>, v: &[f32; 3]) {
    v.iter().for_each(|x| out.extend(x.to_le_bytes()));
}

/// 物品键加件数：键文本、数据项数、各项“键、值长度、原始字节”。
pub(crate) fn key(out: &mut Vec<u8>, key: &ResKey) -> Result<(), String> {
    if key.item.is_empty() {
        return Err("物品键为空".into());
    }
    text(out, &key.item, "物品键")?;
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
    pub fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    pub fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    pub fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    pub fn f32(&mut self) -> Result<f32, String> {
        let v = f32::from_le_bytes(self.take(4)?.try_into().unwrap());
        v.is_finite()
            .then_some(v)
            .ok_or_else(|| "浮点数不是有限值".into())
    }
    pub fn vec3(&mut self) -> Result<[f32; 3], String> {
        Ok([self.f32()?, self.f32()?, self.f32()?])
    }
    pub fn text(&mut self) -> Result<&'a str, String> {
        let n = u16::from_le_bytes(self.take(2)?.try_into().unwrap());
        std::str::from_utf8(self.take(n.into())?).map_err(|_| "文本不是有效 UTF-8".into())
    }
    pub fn key(&mut self) -> Result<ResKey, String> {
        let item = self.text()?;
        if item.is_empty() {
            return Err("物品键为空".into());
        }
        let n = self.u32()? as usize;
        if n > self.0.len() / 6 {
            return Err("数据项计数超出剩余长度".into());
        }
        let mut data: Vec<(String, Vec<u8>)> = Vec::with_capacity(n);
        for _ in 0..n {
            let k = self.text()?;
            if data.last().is_some_and(|(last, _)| last.as_str() >= k) {
                return Err("数据键重复或乱序".into());
            }
            let bytes = self.u32()? as usize;
            data.push((k.to_owned(), self.take(bytes)?.to_vec()));
        }
        Ok(ResKey::new(item, data))
    }
    pub fn finish(self) -> Result<(), String> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err("末尾有多余字节".into())
        }
    }
}
