//! 储罐内容的存档：一个域，位置加容量、液体种类和量。读不出的域保持读档前的样子。

use super::tanks::Tanks;
use mw_logistics::store::Tank;
use mw_runtime::Persist;
use mw_world::BlockPos;

const VERSION: u8 = 1;

pub(crate) struct Domain<'a>(pub(crate) &'a mut Tanks);

fn encode(t: &Tanks) -> Vec<u8> {
    let mut out = vec![VERSION];
    out.extend_from_slice(&(t.all().len() as u32).to_le_bytes());
    for (p, tank) in t.all() {
        for v in [p.x, p.y, p.z] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        let tank = tank.read().unwrap_or_else(|e| e.into_inner());
        let (fluid, amount) = tank.contents().unwrap_or((0, 0));
        for v in [tank.capacity(), fluid, amount] {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    out
}

fn decode(bytes: &[u8]) -> Result<Vec<(BlockPos, Tank)>, String> {
    let mut at = 0usize;
    let mut next = |n: usize| -> Result<&[u8], String> {
        let end = at + n;
        let part = bytes.get(at..end).ok_or("储罐存档被截断")?;
        at = end;
        Ok(part)
    };
    let word = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    if next(1)?[0] != VERSION {
        return Err("储罐存档版本不认识".into());
    }
    let n = word(next(4)?);
    let mut out = Vec::new();
    for _ in 0..n {
        let pos = BlockPos::new(
            word(next(4)?) as i32,
            word(next(4)?) as i32,
            word(next(4)?) as i32,
        );
        let (cap, fluid, amount) = (word(next(4)?), word(next(4)?), word(next(4)?));
        if cap == 0 {
            return Err("储罐存档里的容量不合理".into());
        }
        let mut tank = Tank::new(cap);
        tank.restore((amount > 0).then_some((fluid, amount)));
        out.push((pos, tank));
    }
    if at != bytes.len() {
        return Err("储罐存档末尾有多余的字节".into());
    }
    Ok(out)
}

impl Persist for Domain<'_> {
    fn domain(&self) -> &'static str {
        "tanks"
    }

    fn save_state(&self) -> Vec<u8> {
        encode(self.0)
    }

    fn load_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        for (pos, tank) in decode(bytes)? {
            self.0.restore(pos, tank);
        }
        Ok(())
    }
}

impl Tanks {
    /// 把储罐状态写进存储，返回失败的域和原因。
    pub fn save_state(&mut self, store: &mut dyn mw_runtime::StateStore) -> Vec<String> {
        let d = Domain(self);
        mw_runtime::save_all(store, &[&d])
            .into_iter()
            .map(|(d, e)| format!("{d}：{e}"))
            .collect()
    }

    /// 从存储还原储罐状态，返回失败的域和原因。
    pub fn load_state(&mut self, store: &mut dyn mw_runtime::StateStore) -> Vec<String> {
        let mut d = Domain(self);
        mw_runtime::load_all(store, &mut [&mut d])
    }
}
