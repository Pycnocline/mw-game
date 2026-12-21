//! 工艺卡和制作进度的字节编码。物品按名称存，增删物品不会错位；
//! 名称查不到时整条读取失败，由调用方决定怎么处理。

use crate::card::{Amount, Card, CardKind};
use crate::media::Medium;
use crate::Key;

/// 编号与稳定名称之间的互查，由装配方提供。
pub trait Names {
    fn name(&self, medium: Medium, key: Key) -> Option<String>;
    fn key(&self, medium: Medium, name: &str) -> Option<Key>;
}

const VERSION: u8 = 1;

#[derive(Default)]
pub(crate) struct Out(pub Vec<u8>);

impl Out {
    pub fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    pub fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub fn len(&mut self, n: usize) {
        self.u32(n as u32);
    }
    pub fn res(&mut self, medium: Medium, key: Key, names: &dyn Names) -> Result<(), String> {
        let name = names
            .name(medium, key)
            .ok_or_else(|| format!("没有编号 {key} 的名称"))?;
        self.u8(u8::from(medium == Medium::Fluid));
        self.len(name.len());
        self.0.extend_from_slice(name.as_bytes());
        Ok(())
    }
    pub fn amount(&mut self, a: Amount, names: &dyn Names) -> Result<(), String> {
        self.res(a.medium, a.key, names)?;
        self.u64(a.qty);
        Ok(())
    }
    pub fn card(&mut self, c: &Card, names: &dyn Names) -> Result<(), String> {
        self.u32(c.id);
        self.u8(u8::from(c.kind == CardKind::Process));
        self.u32(c.priority as u32);
        self.u64(c.duration_ms);
        self.u8(u8::from(c.machine.is_some()));
        self.u32(c.machine.unwrap_or(0));
        for list in [&c.inputs, &c.outputs] {
            self.len(list.len());
            for &a in list {
                self.amount(a, names)?;
            }
        }
        self.len(c.maybe.len());
        for &(a, chance) in &c.maybe {
            self.amount(a, names)?;
            self.u8(chance);
        }
        Ok(())
    }
}

pub(crate) struct In<'a>(pub &'a [u8]);

impl<'a> In<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.0.len() < n {
            return Err("数据被截断".into());
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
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
    /// 条数。超过剩余字节数的值一定是坏数据，先挡住，不按它预留内存。
    pub fn len(&mut self) -> Result<usize, String> {
        let n = self.u32()? as usize;
        if n > self.0.len() {
            return Err("条数超出数据长度".into());
        }
        Ok(n)
    }
    pub fn res(&mut self, names: &dyn Names) -> Result<(Medium, Key), String> {
        let medium = if self.u8()? == 0 {
            Medium::Item
        } else {
            Medium::Fluid
        };
        let n = self.len()?;
        let name = std::str::from_utf8(self.take(n)?).map_err(|_| "名称不是文本")?;
        let key = names
            .key(medium, name)
            .ok_or_else(|| format!("当前没有 {name}"))?;
        Ok((medium, key))
    }
    pub fn amount(&mut self, names: &dyn Names) -> Result<Amount, String> {
        let (medium, key) = self.res(names)?;
        Ok(Amount {
            medium,
            key,
            qty: self.u64()?,
        })
    }
    pub fn card(&mut self, names: &dyn Names) -> Result<Card, String> {
        let id = self.u32()?;
        let kind = if self.u8()? == 0 {
            CardKind::Assembly
        } else {
            CardKind::Process
        };
        let priority = self.u32()? as i32;
        let duration_ms = self.u64()?;
        let bound = self.u8()? != 0;
        let id_or_zero = self.u32()?;
        let machine = bound.then_some(id_or_zero);
        let mut lists = [Vec::new(), Vec::new()];
        for list in &mut lists {
            for _ in 0..self.len()? {
                list.push(self.amount(names)?);
            }
        }
        let [inputs, outputs] = lists;
        let mut maybe = Vec::new();
        for _ in 0..self.len()? {
            maybe.push((self.amount(names)?, self.u8()?));
        }
        Ok(Card {
            id,
            kind,
            priority,
            inputs,
            outputs,
            duration_ms,
            machine,
            maybe,
        })
    }
}

/// 一张写好的工艺卡，存进卡物品的附加数据。
pub fn encode_card(card: &Card, names: &dyn Names) -> Result<Vec<u8>, String> {
    let mut o = Out::default();
    o.u8(VERSION);
    o.card(card, names)?;
    Ok(o.0)
}

pub fn decode_card(bytes: &[u8], names: &dyn Names) -> Result<Card, String> {
    let mut i = In(bytes);
    if i.u8()? != VERSION {
        return Err("工艺卡版本不认识".into());
    }
    let card = i.card(names)?;
    if !i.0.is_empty() {
        return Err("工艺卡末尾有多余数据".into());
    }
    Ok(card)
}
