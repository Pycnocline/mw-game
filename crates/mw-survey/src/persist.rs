//! 只在整个域通过校验后替换原状态。各集合按稳定键升序写入。
mod layer;
mod tile;
pub use tile::TileSave;

use crate::{book::valid_name, Book, Layer, Seen, Waypoint};
use mw_save::{Persist, Reader, Writer};
use std::collections::{BTreeMap, BTreeSet};

pub const DOMAIN: &str = "survey";
pub const TILE_DOMAIN: &str = "survey-tiles";
const VERSION: u8 = 1;

fn write_pos(w: &mut Writer, pos: [i64; 3]) {
    for v in pos {
        w.u64(v as u64);
    }
}
fn read_pos(r: &mut Reader<'_>) -> Result<[i64; 3], String> {
    Ok([r.u64()? as i64, r.u64()? as i64, r.u64()? as i64])
}
fn ordered<T: Ord + Copy>(prev: &mut Option<T>, current: T) -> Result<(), String> {
    if prev.is_some_and(|v| v >= current) {
        return Err("存档键重复或未升序排列".into());
    }
    *prev = Some(current);
    Ok(())
}

fn write_book(w: &mut Writer, book: &Book) {
    w.u64(book.next).u32(book.points.len() as u32);
    for p in book.points.values() {
        w.u32(p.id).str(&p.name);
        for c in p.color {
            w.u8(c);
        }
        write_pos(w, p.pos);
        w.u8(p.team as u8 | ((p.beam as u8) << 1));
    }
    w.u8(book.deaths.len() as u8);
    for &pos in &book.deaths {
        write_pos(w, pos);
    }
}

fn read_book(r: &mut Reader<'_>) -> Result<Book, String> {
    let next = r.u64()?;
    let n = r.u32()? as usize;
    if n > Book::LIMIT || next == 0 || next > u64::from(u32::MAX) + 1 {
        return Err("路标数量或下个编号无效".into());
    }
    let mut points = BTreeMap::new();
    let mut prev = Some(0);
    for _ in 0..n {
        let id = r.u32()?;
        ordered(&mut prev, id)?;
        let name = r.str()?;
        if u64::from(id) >= next || !valid_name(name) || name.trim() != name {
            return Err("路标名称或编号无效".into());
        }
        let color = [r.u8()?, r.u8()?, r.u8()?];
        let pos = read_pos(r)?;
        let flags = r.u8()?;
        if flags > 3 {
            return Err("路标标志无效".into());
        }
        points.insert(
            id,
            Waypoint {
                id,
                name: name.to_owned(),
                color,
                pos,
                team: flags & 1 != 0,
                beam: flags & 2 != 0,
            },
        );
    }
    let n = r.u8()?;
    if n > 3 {
        return Err("死亡点过多".into());
    }
    let mut deaths = vec![];
    for _ in 0..n {
        deaths.push(read_pos(r)?);
    }
    Ok(Book {
        next,
        points,
        deaths,
    })
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SurveySave {
    pub layers: BTreeMap<u64, Layer>,
    pub books: BTreeMap<u64, Book>,
    pub seen: BTreeMap<u64, Seen>,
}

impl Persist for SurveySave {
    fn domain(&self) -> &'static str {
        DOMAIN
    }
    fn save_state(&self) -> Vec<u8> {
        let players: BTreeSet<_> = self
            .layers
            .keys()
            .chain(self.books.keys())
            .chain(self.seen.keys())
            .collect();
        let mut w = Writer::new();
        w.u8(VERSION).u32(players.len() as u32);
        for &id in players {
            let (layer, book, seen) = (
                self.layers.get(&id),
                self.books.get(&id),
                self.seen.get(&id),
            );
            let flags = layer.is_some() as u8
                | ((book.is_some() as u8) << 1)
                | ((seen.is_some() as u8) << 2);
            w.u64(id).u8(flags);
            if let Some(layer) = layer {
                layer.write_to(&mut w);
            }
            if let Some(book) = book {
                write_book(&mut w, book);
            }
            if let Some(seen) = seen {
                w.u32(seen.len() as u32);
                for &[x, z] in &seen.0 {
                    w.i32(x).i32(z);
                }
            }
        }
        w.finish()
    }

    fn load_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut r = Reader::new(bytes);
        if r.u8()? != VERSION {
            return Err("勘测存档版本无效".into());
        }
        let mut loaded = Self::default();
        let mut prev = None;
        for _ in 0..r.u32()? {
            let id = r.u64()?;
            ordered(&mut prev, id)?;
            let flags = r.u8()?;
            if !(1..=7).contains(&flags) {
                return Err("玩家勘测数据标志无效".into());
            }
            if flags & 1 != 0 {
                loaded.layers.insert(id, Layer::read_from(&mut r)?);
            }
            if flags & 2 != 0 {
                loaded.books.insert(id, read_book(&mut r)?);
            }
            if flags & 4 != 0 {
                let mut seen = Seen::default();
                let mut prev = None;
                for _ in 0..r.u32()? {
                    let c = [r.i32()?, r.i32()?];
                    ordered(&mut prev, c)?;
                    seen.0.insert(c);
                }
                loaded.seen.insert(id, seen);
            }
        }
        if !r.is_empty() {
            return Err("勘测存档多余字节".into());
        }
        *self = loaded;
        Ok(())
    }
}
