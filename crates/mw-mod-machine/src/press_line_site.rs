//! 压板线接线：主机架本身是一台压板机，排成线时整批压（[`mw_machine::Machine::set_bulk`]），散了就一次压一份。
//!
//! 进出料、供电、存批次都走机器本身，成线后其余各件的每一格都通到主机架
//! （[`mw_machine::Factory::join_bodies`]）。这里记着排成的线，好让读档后旁边区块还没载入时照样整批压。

use mw_machine::press_line::{Found, Line, Part, Parts, MAX_LENGTH, MAX_STANDS};
use mw_machine::Factory;
use mw_world::{delta, put_pos, take_pos, BlockPos, BlockRegistry, World, WorldEvent};
use std::collections::{BTreeMap, BTreeSet};

const VERSION: u8 = 1;

/// 全部压板线。
#[derive(Debug, Default)]
pub struct PressLineSite {
    parts: Parts,
    /// 见过的主机架。
    presses: BTreeSet<BlockPos>,
    /// 主机架位置与它的线。
    formed: BTreeMap<BlockPos, Line>,
}

impl PressLineSite {
    /// 按方块表解析部件编号。
    pub fn new(blocks: &dyn BlockRegistry) -> Self {
        Self {
            parts: Parts::new(blocks),
            ..Self::default()
        }
    }

    /// 主机架 `pos` 所在的线。
    pub fn line(&self, pos: BlockPos) -> Option<&Line> {
        self.formed.get(&pos)
    }

    /// 处理世界变化：只重看碰得到的线。旁边没载入、说不准的保持原样。
    pub fn apply(&mut self, factory: &mut Factory, world: &World, events: &[WorldEvent]) {
        let mut touched = Vec::new();
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, old, new } => {
                    let (was, is) = (self.parts.of(old), self.parts.of(new));
                    if was.is_none() && is.is_none() {
                        continue;
                    }
                    touched.push(pos);
                    if is.is_some_and(|(p, _)| p == Part::Press) {
                        self.presses.insert(pos);
                    } else if self.presses.remove(&pos) {
                        self.set(factory, pos, None);
                    }
                }
                WorldEvent::ChunkLoaded(at) => {
                    let Some(chunk) = world.chunk(at) else {
                        continue;
                    };
                    if !chunk.present().any(|id| self.parts.of(id).is_some()) {
                        continue;
                    }
                    for (p, id) in chunk.iter() {
                        let Some((part, _)) = self.parts.of(id) else {
                            continue;
                        };
                        let pos = at.origin().offset([p.x, p.y, p.z].map(i32::from));
                        touched.push(pos);
                        if part == Part::Press {
                            self.presses.insert(pos);
                        }
                    }
                }
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
        if touched.is_empty() {
            return;
        }
        let near = |a: BlockPos, b: BlockPos| {
            a.y == b.y
                && delta(a.x, b.x)
                    .unsigned_abs()
                    .saturating_add(delta(a.z, b.z).unsigned_abs())
                    <= MAX_LENGTH as u32
        };
        let look = self.presses.iter().copied();
        let look = look.filter(|p| touched.iter().any(|t| near(*p, *t)));
        for press in look.collect::<Vec<_>>() {
            match self.parts.line(world, press) {
                Found::Unloaded => {}
                Found::Line(line) => self.set(factory, press, Some(line)),
                Found::Broken => self.set(factory, press, None),
            }
        }
    }

    /// 把每条线写给机器；机器晚于存档出现时靠它补上。
    pub fn relink(&self, factory: &mut Factory) {
        for (&press, line) in &self.formed {
            self.tell(factory, press, Some(line));
        }
    }

    fn set(&mut self, factory: &mut Factory, press: BlockPos, line: Option<Line>) {
        match line {
            Some(line) => self.formed.insert(press, line),
            None => self.formed.remove(&press),
        };
        self.tell(factory, press, line.as_ref());
    }

    /// 存档字节：版本、条数，每条线是加热炉主格的坐标、机架台数、主机架是第几台、朝向。
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        out.extend((self.formed.len() as u32).to_le_bytes());
        for line in self.formed.values() {
            put_pos(&mut out, line.start);
            out.extend([line.stands, line.main, line.turn]);
        }
        out
    }

    /// 读回存档。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let (&version, rest) = bytes.split_first().ok_or("压板线状态为空")?;
        if version != VERSION || rest.len() < 4 {
            return Err("压板线状态版本不对".into());
        }
        let (count, mut body) = rest.split_at(4);
        let count = u32::from_le_bytes([count[0], count[1], count[2], count[3]]) as usize;
        let mut formed = BTreeMap::new();
        for _ in 0..count {
            let start = take_pos(&mut body)?;
            let (&[stands, main, turn], rest) =
                body.split_first_chunk().ok_or("压板线状态长度不对")?;
            body = rest;
            let line = Line {
                start,
                stands,
                main,
                turn,
            };
            let fits = usize::from(line.stands) <= MAX_STANDS && line.main < line.stands;
            if !fits || line.turn > 3 {
                return Err("压板线的机架不对".into());
            }
            formed.insert(line.press(), line);
        }
        if !body.is_empty() {
            return Err("压板线状态长度不对".into());
        }
        self.presses.extend(formed.keys());
        self.formed = formed;
        Ok(())
    }

    fn tell(&self, factory: &mut Factory, press: BlockPos, line: Option<&Line>) {
        let mut others = Vec::new();
        for (line, (part, at)) in line.iter().flat_map(|l| l.pieces().map(move |p| (l, p))) {
            if part != Part::Press {
                others.extend(self.parts.block(part, line.turn).map(|b| (at, b)));
            }
        }
        factory.join_bodies(press, &others);
        let runs = line.map_or(1, Line::runs);
        let Some(id) = factory.machines.machine_at(press) else {
            return;
        };
        if factory.plant.machine(id).bulk() != runs {
            factory.plant.machine_mut(id).set_bulk(runs);
        }
    }
}
