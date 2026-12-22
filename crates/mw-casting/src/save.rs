//! 砂床和手艺簿的存放与存档字节。

use crate::grid::{Cut, H, W};
use crate::layout::{LAYOUTS, MAX_TIN};
use crate::pour::Pour;
use crate::Bed;
use mw_save::{Reader, Writer};
use std::collections::BTreeMap;

/// 存档域名。
pub const DOMAIN: &str = "sand-casting";
const VERSION: u8 = 1;

/// 世界里的砂床，加上手艺簿：每套铸模铸成过一次后记住的砂床。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Beds {
    beds: BTreeMap<[i32; 3], Bed>,
    book: BTreeMap<usize, Bed>,
}

impl Beds {
    /// `at` 处的砂床；没动过的是一张平的。
    pub fn get(&self, at: [i32; 3]) -> Bed {
        self.beds.get(&at).cloned().unwrap_or_default()
    }

    /// 存下 `at` 处的砂床。
    pub fn set(&mut self, at: [i32; 3], bed: Bed) {
        if bed == Bed::default() {
            self.beds.remove(&at);
        } else {
            self.beds.insert(at, bed);
        }
    }

    /// 砂床被拆掉，挖的槽跟着没了；手艺簿不受影响。
    pub fn remove(&mut self, at: [i32; 3]) {
        self.beds.remove(&at);
    }

    /// 浇一炉。铸成时把这张砂床记进手艺簿。扣料和发货由宿主按 [`Pour::done`] 办。
    pub fn pour(&mut self, at: [i32; 3]) -> Pour {
        let bed = self.get(at);
        let out = bed.pour();
        if out.done() {
            self.book.insert(bed.layout_index(), bed);
        }
        out
    }

    /// 手艺簿里这套铸模的砂床，没铸成过就没有。
    pub fn learned(&self, layout: usize) -> Option<&Bed> {
        self.book.get(&layout)
    }

    /// 把另一本手艺簿里会的也记下来；已经会的不变。
    pub fn learn_from(&mut self, other: &Self) {
        for (layout, bed) in &other.book {
            self.book.entry(*layout).or_insert_with(|| bed.clone());
        }
    }

    /// 照手艺簿把 `at` 处的砂床摆好，返回是否会这一套。
    pub fn recall(&mut self, at: [i32; 3], layout: usize) -> bool {
        let Some(bed) = self.book.get(&layout).cloned() else {
            return false;
        };
        self.set(at, bed);
        true
    }

    /// 既没有动过的砂床也没有手艺。
    pub fn is_empty(&self) -> bool {
        self.beds.is_empty() && self.book.is_empty()
    }

    /// 编码。
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u8(VERSION).u32(self.beds.len() as u32);
        for (at, bed) in &self.beds {
            at.iter().for_each(|v| {
                w.u32(*v as u32);
            });
            put(&mut w, bed);
        }
        w.u32(self.book.len() as u32);
        for bed in self.book.values() {
            put(&mut w, bed);
        }
        w.finish()
    }

    /// 解码；数据不合规则时报错，不猜。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        match r.u8()? {
            VERSION => {}
            v => return Err(format!("不支持的砂床版本 {v}")),
        }
        let mut out = Self::default();
        for _ in 0..r.u32()? {
            let at = [r.u32()? as i32, r.u32()? as i32, r.u32()? as i32];
            out.beds.insert(at, take(&mut r)?);
        }
        for _ in 0..r.u32()? {
            let bed = take(&mut r)?;
            if !bed.pour().done() {
                return Err("手艺簿里的砂床铸不成".into());
            }
            out.book.insert(bed.layout_index(), bed);
        }
        if !r.is_empty() {
            return Err("砂床存档有多余字节".into());
        }
        Ok(out)
    }
}

fn put(w: &mut Writer, bed: &Bed) {
    w.u8(bed.layout as u8).u8(bed.tin as u8);
    for row in bed.cut.rows() {
        w.u32(*row);
    }
}

fn take(r: &mut Reader<'_>) -> Result<Bed, String> {
    let (layout, tin) = (usize::from(r.u8()?), u32::from(r.u8()?));
    if layout >= LAYOUTS.len() || tin > MAX_TIN {
        return Err("砂床的铸模或锡超出范围".into());
    }
    let mut bed = Bed {
        layout,
        tin,
        cut: Cut::default(),
    };
    for y in 0..H {
        let row = r.u32()?;
        if row >> W != 0 {
            return Err("砂床的槽超出边界".into());
        }
        for x in (0..W).filter(|x| (row >> x) & 1 == 1) {
            if !bed.dig((x, y), true) {
                return Err("砂床的槽压住了铸模或浇口".into());
            }
        }
    }
    Ok(bed)
}
