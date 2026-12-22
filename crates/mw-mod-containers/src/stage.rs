//! 暂存差量：每个坐标一条绝对写入，同一操作组内后写覆盖前写。

use crate::wire::{len, slot, Reader};
use crate::MAX_SLOTS;
use mw_runtime::action::{ResKey, Stage};
use std::collections::BTreeMap;

/// 一格内容：稳定物品键加数量，`None` 为空格。
pub type Slot = Option<(ResKey, u32)>;

/// 对一个坐标的绝对写入。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Write {
    /// 移除该容器。
    Remove,
    /// 手动弃置的绝对写入，空内容清除记录。
    Disposal(crate::disposal::Disposal),
    /// 整个容器的新内容，格数即长度。原本不存在则同时创建。
    Image(Vec<Slot>),
    /// 新建一座熔炉：四格内容，燃烧状态为空。只用于创建，已有容器不会收到它。
    Furnace(Vec<Slot>),
    /// 新建一座抽屉柜：容量字（见 [`crate::Chest::cap_word`]）加内容。只用于创建。
    Drawer(u32, Vec<Slot>),
}

type AccessUpdate = ([i32; 3], Option<std::sync::Arc<crate::Access>>);

/// 容器域的暂存差量，可编码。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ContainersStage {
    pub(crate) access: Option<AccessUpdate>,
    pub(crate) writes: BTreeMap<[i32; 3], Write>,
    pub(crate) moves: Vec<Move>,
}

/// 一个容器整个搬到另一处：从哪到哪。
pub type Move = ([i32; 3], [i32; 3]);

impl ContainersStage {
    /// 一次方块动作至多改一个箱罐的归属或名单；与同格槽位共用一次修订。
    pub fn set_access(&mut self, pos: [i32; 3], row: Option<crate::Access>) {
        self.access = Some((pos, row.map(Into::into)));
    }

    /// 该坐标上的写入。
    pub fn write(&self, pos: [i32; 3]) -> Option<&Write> {
        self.writes.get(&pos)
    }

    /// 全部写入，按坐标升序。
    pub fn writes(&self) -> impl Iterator<Item = (&[i32; 3], &Write)> {
        self.writes.iter()
    }

    /// 将已核对的手动弃置点写入同一份交接差量。
    pub fn set_disposal(&mut self, pos: [i32; 3], site: crate::disposal::Disposal) {
        self.put(pos, Write::Disposal(site));
    }

    /// 放置抽屉柜：空柜带上每格容量与换算标记。调用方须先确认该坐标没有容器。
    pub fn create_drawer(&mut self, pos: [i32; 3], spec: crate::DrawerSpec) {
        let flag = if spec.converting {
            crate::CONVERT_FLAG
        } else {
            0
        };
        self.put(pos, Write::Drawer(spec.cap | flag, vec![None; spec.slots]));
    }

    /// 方块连同里面的东西换了地方，燃烧状态和每格容量一起走。在全部写入之后生效，
    /// 先一起取下再一起放，互换位置也不会丢。`from` 没有容器的那条不起作用。
    pub fn relocate(&mut self, moves: impl IntoIterator<Item = Move>) {
        self.moves.extend(moves);
    }

    /// 要搬家的容器。
    pub fn moves(&self) -> &[Move] {
        &self.moves
    }

    /// 每条写入的坐标都换成 `to` 给的那个。调用方须保证不会换到同一处。
    pub fn shifted(mut self, to: impl Fn([i32; 3]) -> [i32; 3]) -> Self {
        self.writes = self.writes.into_iter().map(|(p, w)| (to(p), w)).collect();
        self.access = self.access.map(|(p, a)| (to(p), a));
        self
    }

    /// 并上另一份差量，同一处以后来的为准。
    pub fn absorb(&mut self, other: Self) {
        self.writes.extend(other.writes);
        self.moves.extend(other.moves);
        self.access = other.access.or(self.access.take());
    }

    /// 宿主直接写一条，盖掉这一处先前的写入。
    pub fn put(&mut self, pos: [i32; 3], write: Write) {
        self.writes.insert(pos, write);
    }
}

const VERSION: u8 = 1;
/// 有容器搬家时，先写这个标记、条数和每条的两个坐标，再写其余部分。
const MOVES: u8 = 3;

fn encode_moves(moves: &[Move], out: &mut Vec<u8>) {
    out.push(MOVES);
    out.extend((moves.len() as u32).to_le_bytes());
    for v in moves.iter().flat_map(|(from, to)| from.iter().chain(to)) {
        out.extend(v.to_le_bytes());
    }
}

fn encode_into(stage: &ContainersStage, out: &mut Vec<u8>) -> Result<(), String> {
    if let Some((pos, row)) = &stage.access {
        out.push(2);
        for v in pos {
            out.extend(v.to_le_bytes());
        }
        out.push(u8::from(row.is_some()));
        if let Some(row) = row {
            row.write(out);
        }
    } else {
        out.push(VERSION);
    }
    out.extend(len(stage.writes.len())?);
    for (pos, write) in &stage.writes {
        for v in pos {
            out.extend(v.to_le_bytes());
        }
        match write {
            Write::Remove => out.push(0),
            Write::Disposal(site) => {
                out.push(3);
                site.encode(out)?;
            }
            Write::Drawer(word, slots) => {
                out.push(4);
                out.extend(word.to_le_bytes());
                out.extend(len(slots.len())?);
                for s in slots {
                    slot(out, s)?;
                }
            }
            Write::Image(slots) | Write::Furnace(slots) => {
                out.push(if matches!(write, Write::Furnace(_)) {
                    2
                } else {
                    1
                });
                out.extend(len(slots.len())?);
                for s in slots {
                    slot(out, s)?;
                }
            }
        }
    }
    Ok(())
}

impl Stage for ContainersStage {
    fn is_empty(&self) -> bool {
        self.writes.is_empty() && self.access.is_none() && self.moves.is_empty()
    }

    /// 编码。差量来自已核对的计划，不会超限；超限视为程序错误。
    fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        if !self.moves.is_empty() {
            encode_moves(&self.moves, &mut out);
        }
        encode_into(self, &mut out).expect("暂存差量的长度均在核对时限定");
        out
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader(bytes);
        let mut stage = Self::default();
        let mut head = r.take(1)?[0];
        if head == MOVES {
            for _ in 0..r.word()? {
                stage.moves.push((r.pos()?, r.pos()?));
            }
            head = r.take(1)?[0];
        }
        match head {
            VERSION => {}
            2 => {
                let pos = r.pos()?;
                let next = match r.take(1)?[0] {
                    0 => None,
                    1 => Some(crate::Access::read(&mut r)?),
                    _ => return Err("无效锁记录".into()),
                };
                stage.set_access(pos, next);
            }
            _ => return Err("不支持的暂存差量版本".into()),
        }
        for _ in 0..r.word()? {
            let pos = r.pos()?;
            let write = match r.take(1)?[0] {
                0 => Write::Remove,
                3 => Write::Disposal(crate::disposal::Disposal::read(&mut r)?),
                tag @ (1 | 2 | 4) => {
                    let word = if tag == 4 { r.word()? } else { 0 };
                    let n = r.word()?;
                    if !(1..=MAX_SLOTS).contains(&n) || n as usize > r.0.len() / 2 {
                        return Err(format!("{pos:?} 格数不合理或数据被截断"));
                    }
                    let slots: Result<Vec<Slot>, String> = (0..n).map(|_| r.slot()).collect();
                    if tag == 4 {
                        Write::Drawer(word, slots?)
                    } else if tag == 2 {
                        Write::Furnace(slots?)
                    } else {
                        Write::Image(slots?)
                    }
                }
                t => return Err(format!("未知写入类型 {t}")),
            };
            if stage.writes.insert(pos, write).is_some() {
                return Err(format!("重复坐标 {pos:?}"));
            }
        }
        r.finish()?;
        Ok(stage)
    }
}
