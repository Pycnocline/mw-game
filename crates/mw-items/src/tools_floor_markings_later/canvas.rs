//! 画布：每个面上的贴花与粉笔标记，喷涂、刮除、褪色与自动对齐。

use super::decal::{shape_for, Decal};
use super::{Color, Face, Mark, Pos, SprayError, CHALK_LIFETIME_MS, PAINT_PER_SPRAY};
use mw_coord::coord;
use std::collections::BTreeMap;

const DIRS: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// 一个世界的标线状态：每个面上的贴花与粉笔标记。
#[derive(Clone, Debug)]
pub struct Canvas {
    slots: usize,
    marks: BTreeMap<(Pos, Face), Vec<Mark>>,
    chalk: BTreeMap<(Pos, Face), Vec<u64>>,
}

impl Canvas {
    /// 新建画布，`slots` 为每个面的贴花槽数（数值待设计，由调用方传入）。
    pub fn new(slots: usize) -> Self {
        Canvas {
            slots,
            marks: BTreeMap::new(),
            chalk: BTreeMap::new(),
        }
    }

    /// 某个面上的贴花，按绘制先后。
    pub fn marks(&self, at: Pos, face: Face) -> &[Mark] {
        self.marks.get(&(at, face)).map_or(&[], |v| v.as_slice())
    }

    /// 喷涂：从罐内涂料 `paint` 扣 1 点并在该面加一个贴花。
    /// 失败时不扣涂料、不改画布。
    pub fn spray(
        &mut self,
        paint: &mut u32,
        at: Pos,
        face: Face,
        mark: Mark,
    ) -> Result<(), SprayError> {
        if *paint < PAINT_PER_SPRAY {
            return Err(SprayError::NoPaint);
        }
        let v = self.marks.entry((at, face)).or_default();
        if v.len() >= self.slots {
            return Err(SprayError::SlotsFull);
        }
        v.push(mark);
        *paint -= PAINT_PER_SPRAY;
        Ok(())
    }

    /// 刮刀：清除该面最上层的贴花并返回它；不返还涂料，不触碰方块。
    pub fn scrape(&mut self, at: Pos, face: Face) -> Option<Mark> {
        let v = self.marks.get_mut(&(at, face))?;
        let m = v.pop();
        if v.is_empty() {
            self.marks.remove(&(at, face));
        }
        m
    }

    /// 粉笔：在该面画一个临时标记，不占贴花槽、不耗涂料，`now_ms` 起存留两分钟。
    pub fn chalk(&mut self, at: Pos, face: Face, now_ms: u64) {
        self.chalk
            .entry((at, face))
            .or_default()
            .push(now_ms + CHALK_LIFETIME_MS);
    }

    /// 某个面在 `now_ms` 时仍可见的粉笔标记数。
    pub fn chalk_count(&self, at: Pos, face: Face, now_ms: u64) -> usize {
        self.chalk
            .get(&(at, face))
            .map_or(0, |v| v.iter().filter(|t| **t > now_ms).count())
    }

    /// 清理 `now_ms` 时已褪去的粉笔标记，与是否查询无关，结果只取决于游戏时间。
    pub fn expire_chalk(&mut self, now_ms: u64) {
        self.chalk.retain(|_, v| {
            v.retain(|t| *t > now_ms);
            !v.is_empty()
        });
    }

    /// 玩家看得到的贴花：紫外涂料只在 `uv_light` 为真时可见。
    pub fn visible(&self, at: Pos, face: Face, uv_light: bool) -> Vec<Mark> {
        self.marks(at, face)
            .iter()
            .filter(|m| !m.uv || uv_light)
            .copied()
            .collect()
    }

    fn route_index(&self, at: Pos) -> Option<usize> {
        self.marks
            .get(&(at, Face::Floor))?
            .iter()
            .rposition(|m| m.decal.is_route())
    }

    fn mask_at(&self, at: Pos) -> u8 {
        (0..4u8).fold(0, |acc, d| {
            let (dx, dz) = DIRS[d as usize];
            let n = (at.0 + coord(dx), at.1, at.2 + coord(dz));
            acc | (u8::from(self.route_index(n).is_some()) << d)
        })
    }

    /// 贴花对齐：在地面格铺一段线型贴花，形状按已有邻居自动选取，
    /// 同时把已有邻居按新的连接情况换形（直线接出岔口变丁字、再变十字，拐弯变转角）。
    /// 铺的每格耗 1 点涂料；邻居换形不耗涂料也不占槽。返回新格实际用的形状与旋转。
    pub fn lay_route(
        &mut self,
        paint: &mut u32,
        at: Pos,
        color: Color,
        uv: bool,
    ) -> Result<(Decal, u8), SprayError> {
        let (decal, rot) = shape_for(self.mask_at(at));
        self.spray(
            paint,
            at,
            Face::Floor,
            Mark {
                decal,
                color,
                uv,
                rot,
            },
        )?;
        for (dx, dz) in DIRS.iter() {
            let n = (at.0 + coord(*dx), at.1, at.2 + coord(*dz));
            if let Some(i) = self.route_index(n) {
                let (decal, rot) = shape_for(self.mask_at(n));
                let m = &mut self.marks.get_mut(&(n, Face::Floor)).expect("存在")[i];
                m.decal = decal;
                m.rot = rot;
            }
        }
        Ok((decal, rot))
    }
}
