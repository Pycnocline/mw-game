//! 归属、授权与设备的规范编码。日志、存档与所有者窗口共用同一条记录。

use crate::wire::{len, Reader};
use crate::{Access, Locks, MAX_PLAYERS};
use mw_logistics::logistics_x_later::PORTS;

const OWNER: &[u8] = b"LKW1";

impl Access {
    pub(crate) fn write(&self, out: &mut Vec<u8>) {
        out.extend(self.owner.to_le_bytes());
        out.push(u8::from(self.locked()));
        if self.locked() {
            out.extend((self.players().len() as u16).to_le_bytes());
            for &id in self.players() {
                out.extend(id.to_le_bytes());
            }
            out.push(
                (1..=PORTS)
                    .filter(|&id| self.device(id))
                    .fold(0, |m, id| m | (1 << id)),
            );
        }
    }

    pub(crate) fn read(r: &mut Reader<'_>) -> Result<Self, String> {
        let by = r.time()?;
        let mut access = Self::placed(by);
        match r.take(1)?[0] {
            0 => return Ok(access),
            1 => access.install(by, true),
            _ => return Err("容器锁状态无效".into()),
        };
        let count = u16::from_le_bytes(r.take(2)?.try_into().unwrap()) as usize;
        if count > MAX_PLAYERS {
            return Err("容器授权名单过长".into());
        }
        for _ in 0..count {
            if !access.edit(by, false, r.word()?, true) {
                return Err("重复或无效的授权玩家".into());
            }
        }
        let devices = r.take(1)?[0];
        if devices & 1 != 0 {
            return Err("设备编号无效".into());
        }
        for id in 1..=PORTS {
            if devices & (1 << id) != 0 {
                access.edit(by, true, id, true);
            }
        }
        Ok(access)
    }

    /// 仅向放置者附送名单；其他已授权玩家只收到原窗口。
    pub fn owner_window(&self, data: Vec<u8>, who: u64) -> Vec<u8> {
        if self.owner != who {
            return data;
        }
        let mut out = Vec::with_capacity(16 + self.players().len() * 4 + data.len());
        out.extend(OWNER);
        self.write(&mut out);
        out.extend(data);
        out
    }

    /// 拆出窗口附带的名单。原箱子及储罐的载荷均保持不变。
    pub fn window(data: &[u8]) -> Result<(Option<Self>, &[u8]), String> {
        let Some(bytes) = data.strip_prefix(OWNER) else {
            return Ok((None, data));
        };
        let mut r = Reader(bytes);
        let row = Self::read(&mut r)?;
        if r.0.is_empty() {
            return Err("缺少箱罐窗口数据".into());
        }
        Ok((Some(row), r.0))
    }
}

impl Locks {
    /// 按坐标升序存档，与 chests v3 相互独立。
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        let mut out = vec![1];
        out.extend(len(self.rows.len())?);
        for (pos, access) in &self.rows {
            for v in pos {
                out.extend(v.to_le_bytes());
            }
            access.write(&mut out);
        }
        Ok(out)
    }

    /// 拒绝损坏、重复坐标、越界和尾随字节。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader(bytes);
        if r.take(1)? != [1] {
            return Err("容器锁版本不支持".into());
        }
        let mut out = Self::default();
        for _ in 0..r.word()? {
            let pos = r.pos()?;
            if out.get(pos).is_some() {
                return Err("容器锁坐标重复".into());
            }
            out.set(pos, Some(Access::read(&mut r)?.into()));
        }
        r.finish()?;
        Ok(out)
    }
}
