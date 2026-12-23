//! 存档：小端字节，读回后逐项核对，坏档报错而不丢货。

use std::fmt;

use crate::lane::{Lane, Lanes};
use crate::port::{Port, Pos, Stock};
use crate::ship::{Phase, Ship};

const VERSION: u8 = 1;

/// 存档读不回来。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadError;

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("sea lane save is damaged")
    }
}

impl std::error::Error for LoadError {}

impl Lanes {
    /// 存成字节。
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        word(&mut out, self.rest);
        word(&mut out, self.ports.len() as u64);
        for (at, port) in &self.ports {
            pos(&mut out, *at);
            word(&mut out, u64::from(port.cranes));
            stock(&mut out, &port.outbound);
            stock(&mut out, &port.inbound);
        }
        word(&mut out, self.lanes.len() as u64);
        for lane in &self.lanes {
            pos(&mut out, lane.ends[0]);
            pos(&mut out, lane.ends[1]);
            let (kind, n) = match lane.ship.phase {
                Phase::Unload => (0, 0),
                Phase::Load { idle } => (1, idle),
                Phase::Sail { left } => (2, left),
            };
            out.extend([lane.ship.at, kind]);
            word(&mut out, n);
            word(&mut out, lane.ship.lift);
            stock(&mut out, &lane.ship.hold);
        }
        out
    }

    /// 从字节读回。
    pub fn load(bytes: &[u8]) -> Result<Self, LoadError> {
        let mut r = Reader(bytes);
        let lanes = r.lanes().ok_or(LoadError)?;
        if r.0.is_empty() {
            Ok(lanes)
        } else {
            Err(LoadError)
        }
    }
}

fn word(out: &mut Vec<u8>, n: u64) {
    out.extend(n.to_le_bytes());
}

fn pos(out: &mut Vec<u8>, at: Pos) {
    out.extend(at.iter().flat_map(|c| c.to_le_bytes()));
}

fn stock(out: &mut Vec<u8>, goods: &Stock) {
    word(out, goods.len() as u64);
    for (item, n) in goods {
        out.extend(item.to_le_bytes());
        word(out, *n);
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, tail) = self.0.split_first_chunk::<N>()?;
        self.0 = tail;
        Some(*head)
    }

    fn word(&mut self) -> Option<u64> {
        self.take().map(u64::from_le_bytes)
    }

    fn pos(&mut self) -> Option<Pos> {
        let mut out = [0; 3];
        for c in &mut out {
            *c = i32::from_le_bytes(self.take()?);
        }
        Some(out)
    }

    fn stock(&mut self) -> Option<Stock> {
        let mut out = Stock::new();
        for _ in 0..self.word()? {
            let item = u32::from_le_bytes(self.take()?);
            let n = self.word()?;
            if n == 0 || out.insert(item, n).is_some() {
                return None;
            }
        }
        Some(out)
    }

    fn lanes(&mut self) -> Option<Lanes> {
        if self.take()? != [VERSION] {
            return None;
        }
        let mut out = Lanes {
            rest: self.word()?,
            ..Lanes::default()
        };
        for _ in 0..self.word()? {
            let at = self.pos()?;
            let port = Port {
                cranes: u32::try_from(self.word()?).ok()?,
                outbound: self.stock()?,
                inbound: self.stock()?,
            };
            if out.ports.insert(at, port).is_some() {
                return None;
            }
        }
        for _ in 0..self.word()? {
            let ends = [self.pos()?, self.pos()?];
            // 借结航线的检查核对两头：都是码头、没被占用、不太近。
            out.link(ends[0], ends[1]).ok()?;
            let [at, kind] = self.take()?;
            let n = self.word()?;
            let phase = match kind {
                0 => Phase::Unload,
                1 => Phase::Load { idle: n },
                2 => Phase::Sail { left: n },
                _ => return None,
            };
            let ship = Ship {
                at: (at < 2).then_some(at)?,
                phase,
                lift: self.word()?,
                hold: self.stock()?,
            };
            let lane: &mut Lane = out.lanes.iter_mut().find(|l| l.ends == ends)?;
            lane.ship = ship;
        }
        Some(out)
    }
}
