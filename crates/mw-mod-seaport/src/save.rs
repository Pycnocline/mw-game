//! 存档：调度台、岸桥和航线。

use mw_sea_lane::{Lanes, Pos};

use crate::berth::Crane;
use crate::site::{Desk, SeaportSite, MAX_ROUTE};

const VERSION: u8 = 1;

impl SeaportSite {
    /// 存成字节。
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        count(&mut out, self.desks.len());
        for (p, d) in &self.desks {
            pos(&mut out, *p);
            out.extend(d.route.to_le_bytes());
            out.push(u8::from(d.powered));
        }
        count(&mut out, self.cranes.len());
        for (p, c) in &self.cranes {
            pos(&mut out, *p);
            out.extend([c.turn, u8::from(c.water.is_some())]);
            out.extend(c.water.unwrap_or(0).to_le_bytes());
        }
        out.extend(self.lanes.save());
        out
    }

    /// 从字节读回，替换现有状态；读不出时保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut next = Self {
            desk_blocks: self.desk_blocks.clone(),
            crane_blocks: self.crane_blocks.clone(),
            water: self.water,
            ..Self::default()
        };
        next.read(&mut Reader(bytes)).ok_or("港口状态损坏")?;
        *self = next;
        Ok(())
    }

    fn read(&mut self, r: &mut Reader<'_>) -> Option<()> {
        if r.take()? != [VERSION] {
            return None;
        }
        for _ in 0..r.count()? {
            let p = r.pos()?;
            let route = u16::from_le_bytes(r.take()?);
            let powered = r.flag()?;
            if route > MAX_ROUTE {
                return None;
            }
            self.desks.insert(p, Desk { route, powered });
        }
        for _ in 0..r.count()? {
            let p = r.pos()?;
            let [turn] = r.take()?;
            let wet = r.flag()?;
            let water = Some(i32::from_le_bytes(r.take()?)).filter(|_| wet);
            if turn > 3 {
                return None;
            }
            self.cranes.insert(p, Crane { turn, water });
        }
        self.lanes = Lanes::load(r.0).ok()?;
        // 每座调度台都要有自己的堆场，反过来也一样，不然货没人认。
        let same = self.lanes.ports().eq(self.desks.keys().copied());
        same.then_some(())
    }
}

fn count(out: &mut Vec<u8>, n: usize) {
    out.extend((n as u32).to_le_bytes());
}

fn pos(out: &mut Vec<u8>, p: Pos) {
    out.extend(p.iter().flat_map(|c| c.to_le_bytes()));
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, tail) = self.0.split_first_chunk::<N>()?;
        self.0 = tail;
        Some(*head)
    }

    fn count(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }

    fn flag(&mut self) -> Option<bool> {
        match self.take()? {
            [0] => Some(false),
            [1] => Some(true),
            _ => None,
        }
    }

    fn pos(&mut self) -> Option<Pos> {
        let mut out = [0; 3];
        for c in &mut out {
            *c = i32::from_le_bytes(self.take()?);
        }
        Some(out)
    }
}
