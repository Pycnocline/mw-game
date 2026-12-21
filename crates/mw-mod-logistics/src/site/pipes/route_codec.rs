//! 调度网存档的字节编码：位置、物品名、模块。物品按稳定名称存，认不出名称的丢掉。

use super::*;
use mw_pathfind::logistics_routed_pipes::Module;
use mw_pathfind::logistics_routed_pipes_later::Plug;

pub(super) const NONE: u16 = u16::MAX;

pub(super) struct Out(pub(super) Vec<u8>);

impl Out {
    pub(super) fn pos(&mut self, p: BlockPos) {
        for v in [p.x, p.y, p.z] {
            self.0.extend(v.to_le_bytes());
        }
    }
    pub(super) fn key(&mut self, k: Option<&str>) {
        match k {
            Some(k) => {
                self.0.extend((k.len() as u16).to_le_bytes());
                self.0.extend(k.as_bytes());
            }
            None => self.0.extend(NONE.to_le_bytes()),
        }
    }
    pub(super) fn keys(&mut self, names: &[String]) {
        self.0.push(names.len() as u8);
        for n in names {
            self.key(Some(n));
        }
    }
}

pub(super) struct In<'a>(pub(super) &'a [u8]);

impl<'a> In<'a> {
    pub(super) fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.0.len() < n {
            return Err("调度网存档被截断".into());
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    pub(super) fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    pub(super) fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(
            self.take(2)?.try_into().map_err(|_| "长度")?,
        ))
    }
    pub(super) fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().map_err(|_| "长度")?,
        ))
    }
    pub(super) fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().map_err(|_| "长度")?,
        ))
    }
    pub(super) fn pos(&mut self) -> Result<BlockPos, String> {
        let (x, y, z) = (self.u32()? as i32, self.u32()? as i32, self.u32()? as i32);
        Ok(BlockPos::new(x, y, z))
    }
    /// 物品名；`None` 编码为空，名称认不出为 `Some(None)`。
    pub(super) fn item(
        &mut self,
        id: &dyn Fn(&str) -> Option<u32>,
    ) -> Result<Option<Option<u32>>, String> {
        let len = self.u16()?;
        if len == NONE {
            return Ok(None);
        }
        let name = std::str::from_utf8(self.take(len as usize)?).map_err(|_| "物品名不是文本")?;
        Ok(Some(id(name)))
    }
    /// 一份名单；有认不出的名称返回 `None`，整份作废。
    pub(super) fn list(
        &mut self,
        id: &dyn Fn(&str) -> Option<u32>,
    ) -> Result<Option<Vec<u32>>, String> {
        let n = self.u8()?;
        let mut out = Some(Vec::new());
        for _ in 0..n {
            match (self.item(id)?.flatten(), out.as_mut()) {
                (Some(i), Some(v)) => v.push(i),
                _ => out = None,
            }
        }
        Ok(out)
    }
}

pub(super) fn names(list: &[u32], name: &dyn Fn(u32) -> Option<String>) -> Option<Vec<String>> {
    list.iter().map(|&i| name(i)).collect()
}

pub(super) fn write_plug(o: &mut Out, p: &Plug, name: &dyn Fn(u32) -> Option<String>) -> bool {
    let mark = o.0.len();
    let ok = match p {
        Plug::Core(Module::Receive { item, priority }) => {
            let key = item.map(name);
            if key.as_ref().is_some_and(|k| k.is_none()) {
                false
            } else {
                o.0.push(0);
                o.key(key.as_ref().and_then(|k| k.as_deref()));
                o.0.extend(priority.to_le_bytes());
                true
            }
        }
        Plug::Core(Module::Supply { whitelist, reserve }) => match names(whitelist, name) {
            Some(n) => {
                o.0.push(1);
                o.keys(&n);
                o.0.extend(reserve.to_le_bytes());
                true
            }
            None => false,
        },
        Plug::Core(Module::Maintain { item, target }) => match name(*item) {
            Some(k) => {
                o.0.push(2);
                o.key(Some(&k));
                o.0.extend(target.to_le_bytes());
                true
            }
            None => false,
        },
        Plug::Core(Module::Desk) => {
            o.0.push(3);
            true
        }
        Plug::Extract { tier, whitelist } => match names(whitelist, name) {
            Some(n) => {
                o.0.push(4);
                o.0.push(*tier);
                o.keys(&n);
                true
            }
            None => false,
        },
        Plug::Sweep => {
            o.0.push(5);
            true
        }
        Plug::Terminus { capacity } => {
            o.0.push(6);
            o.0.extend(capacity.to_le_bytes());
            true
        }
    };
    if !ok {
        o.0.truncate(mark);
    }
    ok
}

pub(super) fn read_plug(
    r: &mut In,
    id: &dyn Fn(&str) -> Option<u32>,
) -> Result<Option<Plug>, String> {
    Ok(match r.u8()? {
        0 => {
            let item = r.item(id)?;
            let priority = r.u32()?;
            match item {
                None => Some(Plug::Core(Module::Receive {
                    item: None,
                    priority,
                })),
                Some(Some(i)) => Some(Plug::Core(Module::Receive {
                    item: Some(i),
                    priority,
                })),
                Some(None) => None,
            }
        }
        1 => {
            let list = r.list(id)?;
            let reserve = r.u32()?;
            list.map(|whitelist| Plug::Core(Module::Supply { whitelist, reserve }))
        }
        2 => {
            let item = r.item(id)?.flatten();
            let target = r.u32()?;
            item.map(|item| Plug::Core(Module::Maintain { item, target }))
        }
        3 => Some(Plug::Core(Module::Desk)),
        4 => {
            let tier = r.u8()?;
            let list = r.list(id)?;
            list.map(|whitelist| Plug::Extract { tier, whitelist })
        }
        5 => Some(Plug::Sweep),
        6 => Some(Plug::Terminus { capacity: r.u32()? }),
        _ => return Err("调度网存档里有不认识的模块".into()),
    })
}
