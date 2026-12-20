//! 箱、炉共用的稳定物品键与附加数据编码。长度取字节数，任何字段超限都中止快照。
use mw_items::{ItemData, ItemRegistry, ItemStack};
use mw_world::BlockPos;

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

pub(crate) fn slot(
    out: &mut Vec<u8>,
    stack: Option<ItemStack>,
    items: &ItemRegistry,
) -> Result<(), String> {
    let Some(s) = stack else {
        return text(out, "", "空槽");
    };
    if s.item.0 as usize >= items.len() || s.count == 0 {
        return Err("物品编号或数量无效".into());
    }
    let key = &items.get(s.item).key;
    if key.is_empty() {
        return Err("物品键为空".into());
    }
    text(out, key, "物品键")?;
    out.extend(s.count.to_le_bytes());
    let Some(id) = s.data else {
        out.extend(0u32.to_le_bytes());
        return Ok(());
    };
    let data = items.try_item_data(id).ok_or("物品数据句柄未登记")?;
    out.extend(len(data.len())?);
    for (key, value) in data.iter() {
        text(out, key, "数据键")?;
        out.extend(len(value.len())?);
        out.extend(value);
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
    pub fn pos(&mut self) -> Result<BlockPos, String> {
        Ok(BlockPos::new(
            self.word()? as i32,
            self.word()? as i32,
            self.word()? as i32,
        ))
    }
    pub fn text(&mut self) -> Result<&'a str, String> {
        let n = u16::from_le_bytes(self.take(2)?.try_into().unwrap());
        std::str::from_utf8(self.take(n.into())?).map_err(|_| "文本不是有效 UTF-8".into())
    }
    pub fn slot(
        &mut self,
        items: &ItemRegistry,
        legacy: bool,
    ) -> Result<Option<ItemStack>, String> {
        let key = self.text()?;
        if key.is_empty() {
            return Ok(None);
        }
        let count = self.word()?;
        if count == 0 {
            return Err("非空槽的数量不能为零".into());
        }
        let item = items
            .id(key)
            .ok_or_else(|| format!("当前物品表没有 {key}"))?;
        let mut stack = ItemStack::new(item, count);
        if !legacy {
            let n = self.word()? as usize;
            if n > self.0.len() / 6 {
                return Err("数据项计数超出剩余长度".into());
            }
            let mut data = ItemData::new();
            for _ in 0..n {
                let k = self.text()?;
                if data
                    .last_key_value()
                    .is_some_and(|(last, _)| last.as_str() >= k)
                {
                    return Err("数据键重复或乱序".into());
                }
                let bytes = self.word()? as usize;
                data.insert(k.to_owned(), self.take(bytes)?.to_vec());
            }
            stack.data = items.intern_data(data);
        }
        Ok(Some(stack))
    }
    pub fn finish(self) -> Result<(), String> {
        if !self.0.is_empty() {
            return Err("存档末尾有多余字节".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_bytes_round_trip_across_catalogs_without_serializing_handles() {
        let (first, _) = crate::default_items().unwrap();
        let (second, _) = crate::default_items().unwrap();
        let raw = ItemStack::new(first.id("stone").unwrap(), 2);
        let a = first.with_entry(raw, "a", Some(Vec::new()));
        let b = first.with_entry(a, "x", Some(vec![0, 255]));
        let mut bytes = Vec::new();
        slot(&mut bytes, Some(b), &first).unwrap();
        assert_eq!(
            bytes,
            b"\x05\0stone\x02\0\0\0\x02\0\0\0\x01\0a\0\0\0\0\x01\0x\x02\0\0\0\0\xff"
        );
        let mut r = Reader(&bytes);
        let decoded = r.slot(&second, false).unwrap().unwrap();
        r.finish().unwrap();
        assert_eq!(decoded.count, 2);
        assert_ne!(decoded.data, b.data);
        assert_eq!(second.entry(decoded, "a").unwrap(), Vec::<u8>::new());
        assert_eq!(second.entry(decoded, "x").unwrap(), [0, 255]);
        let mut duplicate = bytes.clone();
        duplicate[24] = b'a';
        assert!(Reader(&duplicate).slot(&second, false).is_err());
        for end in 0..bytes.len() {
            assert!(Reader(&bytes[..end]).slot(&second, false).is_err());
        }
    }

    #[test]
    fn text_limit_round_trips_the_last_complete_codepoint() {
        let value = format!("{}汉", "a".repeat(65532));
        let mut out = Vec::new();
        text(&mut out, &value, "name").unwrap();
        let mut r = Reader(&out);
        assert_eq!(r.text().unwrap(), value);
        r.finish().unwrap();
        let n = out.len();
        assert!(text(&mut out, &format!("a{value}"), "name").is_err());
        assert_eq!(out.len(), n);
    }
}
