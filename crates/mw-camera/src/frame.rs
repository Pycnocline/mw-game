//! 画面的线上格式。全部小端序。
//!
//! ```text
//! 头   "MWC1"  u8 类型(0 首帧 / 1 差量 / 2 黑屏)  u8 标志(1 = 已截断)  u32 修订号  u64 游戏毫秒
//! 黑屏帧到此为止，游戏毫秒是最后一次有画面的时刻。
//! 盒   i32×3 起点  i8×9 三个方向  u8×3 尺寸
//! 方块 首帧：u16 段数，每段 u16 长度、u16 方块号，按格子序号铺开，段没铺到的格子视为空
//!      差量：u16 项数，每项 u16 格子序号、u16 方块号
//! 标记 u16 机器数，每台 u16 序号、u8 状态、u16 进度、u32 缺口
//!      u16 货物数，每批 u16 序号、u16 物品、u32 数量
//!      u16 实体数，每个 i32×3 位置(1/32 格)、u8 是否玩家、u16 生物种类
//! ```
//!
//! 差量只能接在修订号小 1 的画面后面；接不上就要重新订阅取首帧。
//! 标记清单每帧都是完整的。

use crate::{Actor, ActorKind, Cargo, Machine, Volume};

/// 单帧上限（字节）。
pub const MAX_FRAME_BYTES: usize = 64 * 1024;
/// 每类标记的条数上限，超出的丢掉远处的。
pub(crate) const MAX_MARKS: usize = 1024;
const MAGIC: &[u8; 4] = b"MWC1";

/// 方块部分。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Blocks {
    /// 首帧：连续段 `(长度, 方块号)`。
    Runs(Vec<(u16, u16)>),
    /// 差量：`(格子序号, 方块号)`。
    Changes(Vec<(u16, u16)>),
}

/// 一帧画面。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    /// 修订号，每出一帧加一。
    pub rev: u32,
    /// 游戏毫秒；黑屏帧是最后一次有画面的时刻。
    pub game_ms: u64,
    /// 超过上限，丢掉了远处内容。
    pub truncated: bool,
    /// 画面内容；黑屏为 `None`。
    pub view: Option<View>,
}

/// 有画面时的内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    /// 视野盒。
    pub volume: Volume,
    /// 方块。
    pub blocks: Blocks,
    /// 机器，`pos` 已在视野内。
    pub machines: Vec<Machine>,
    /// 在途货物。
    pub cargo: Vec<Cargo>,
    /// 实体。
    pub actors: Vec<Actor>,
}

/// 解码失败。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodeError;

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("监控画面格式错误")
    }
}

impl std::error::Error for DecodeError {}

impl Frame {
    /// 编成字节。机器与货物须在视野内，视野外的条目会被略去。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        let kind = match self.view.as_ref().map(|v| &v.blocks) {
            Some(Blocks::Runs(_)) => 0u8,
            Some(Blocks::Changes(_)) => 1,
            None => 2,
        };
        out.extend([kind, u8::from(self.truncated)]);
        out.extend(self.rev.to_le_bytes());
        out.extend(self.game_ms.to_le_bytes());
        let Some(view) = &self.view else {
            return out;
        };
        let vol = &view.volume;
        out.extend(vol.origin.iter().flat_map(|v| v.to_le_bytes()));
        out.extend(vol.axes.iter().flatten().map(|&v| v as u8));
        out.extend(vol.size);
        let (Blocks::Runs(pairs) | Blocks::Changes(pairs)) = &view.blocks;
        put_len(&mut out, pairs.len());
        for &(a, b) in pairs {
            out.extend(a.to_le_bytes());
            out.extend(b.to_le_bytes());
        }
        let cell = |pos| vol.index(pos).map(|i| i as u16);
        let machines: Vec<_> = view
            .machines
            .iter()
            .filter_map(|machine| Some((cell(machine.pos)?, machine)))
            .collect();
        put_len(&mut out, machines.len());
        for (i, m) in machines {
            out.extend(i.to_le_bytes());
            out.push(m.status);
            out.extend(m.progress.to_le_bytes());
            out.extend(m.shortfall.to_le_bytes());
        }
        let cargo: Vec<_> = view
            .cargo
            .iter()
            .filter_map(|batch| Some((cell(batch.pos)?, batch)))
            .collect();
        put_len(&mut out, cargo.len());
        for (i, c) in cargo {
            out.extend(i.to_le_bytes());
            out.extend(c.item.to_le_bytes());
            out.extend(c.count.to_le_bytes());
        }
        put_len(&mut out, view.actors.len());
        for a in &view.actors {
            out.extend(a.pos.iter().flat_map(|v| v.to_le_bytes()));
            let (player, species) = match a.kind {
                ActorKind::Player => (1, 0),
                ActorKind::Creature(s) => (0, s),
            };
            out.push(player);
            out.extend(species.to_le_bytes());
        }
        out
    }

    /// 解码 [`Frame::encode`] 的结果。
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader(bytes);
        if r.take::<4>()? != *MAGIC {
            return Err(DecodeError);
        }
        let [kind, flags] = r.take()?;
        let rev = u32::from_le_bytes(r.take()?);
        let game_ms = u64::from_le_bytes(r.take()?);
        let view = if kind == 2 { None } else { Some(r.view(kind)?) };
        if !r.0.is_empty() {
            return Err(DecodeError);
        }
        Ok(Self {
            rev,
            game_ms,
            truncated: flags & 1 != 0,
            view,
        })
    }
}

fn put_len(out: &mut Vec<u8>, n: usize) {
    out.extend((n.min(usize::from(u16::MAX)) as u16).to_le_bytes());
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], DecodeError> {
        let (head, rest) = self.0.split_first_chunk::<N>().ok_or(DecodeError)?;
        self.0 = rest;
        Ok(*head)
    }

    fn u16(&mut self) -> Result<u16, DecodeError> {
        Ok(u16::from_le_bytes(self.take()?))
    }

    fn u32(&mut self) -> Result<u32, DecodeError> {
        Ok(u32::from_le_bytes(self.take()?))
    }

    fn point(&mut self) -> Result<[i32; 3], DecodeError> {
        let mut p = [0; 3];
        for v in &mut p {
            *v = i32::from_le_bytes(self.take()?);
        }
        Ok(p)
    }

    fn view(&mut self, kind: u8) -> Result<View, DecodeError> {
        let origin = self.point()?;
        let mut axes = [[0i8; 3]; 3];
        for v in axes.iter_mut().flatten() {
            *v = i8::from_le_bytes(self.take()?);
        }
        let volume = Volume {
            origin,
            axes,
            size: self.take()?,
        };
        let pairs = (0..self.u16()?)
            .map(|_| Ok((self.u16()?, self.u16()?)))
            .collect::<Result<Vec<_>, DecodeError>>()?;
        let blocks = match kind {
            0 => Blocks::Runs(pairs),
            1 => Blocks::Changes(pairs),
            _ => return Err(DecodeError),
        };
        let place = |i: u16| -> Result<[i32; 3], DecodeError> {
            let i = usize::from(i);
            (i < volume.cells())
                .then(|| volume.position(i))
                .ok_or(DecodeError)
        };
        let machines = (0..self.u16()?)
            .map(|_| {
                Ok(Machine {
                    pos: place(self.u16()?)?,
                    status: self.take::<1>()?[0],
                    progress: self.u16()?,
                    shortfall: self.u32()?,
                })
            })
            .collect::<Result<_, DecodeError>>()?;
        let cargo = (0..self.u16()?)
            .map(|_| {
                Ok(Cargo {
                    pos: place(self.u16()?)?,
                    item: self.u16()?,
                    count: self.u32()?,
                })
            })
            .collect::<Result<_, DecodeError>>()?;
        let actors = (0..self.u16()?)
            .map(|_| {
                let pos = self.point()?;
                let [player] = self.take()?;
                let species = self.u16()?;
                let kind = if player == 1 {
                    ActorKind::Player
                } else {
                    ActorKind::Creature(species)
                };
                Ok(Actor { pos, kind })
            })
            .collect::<Result<_, DecodeError>>()?;
        Ok(View {
            volume,
            blocks,
            machines,
            cargo,
            actors,
        })
    }
}
