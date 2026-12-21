//! 已探索的列：玩家走过、加载过的地方都会留在地图上，离开后也不消失。

use crate::column::{Column, MapSource};
use std::collections::HashMap;

/// 已探索地表列的缓存。
#[derive(Default)]
pub struct MapCache {
    cols: HashMap<(i32, i32), Column>,
    cursor: usize,
}

impl MapCache {
    /// 读取 (x, z) 处已缓存的列。
    pub fn get(&self, x: i32, z: i32) -> Option<Column> {
        self.cols.get(&(x, z)).copied()
    }

    /// 已缓存的列数。
    pub fn len(&self) -> usize {
        self.cols.len()
    }

    /// 缓存是否为空。
    pub fn is_empty(&self) -> bool {
        self.cols.is_empty()
    }

    /// 存成字节：每列 16 字节（x、z、高度各 4 字节小端，颜色 3 字节，水深 1 字节）。
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.cols.len() * 16);
        for (&(x, z), c) in &self.cols {
            for v in [x, z, c.height] {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.extend_from_slice(&c.color);
            out.push(c.water);
        }
        out
    }

    /// 读回 [`Self::to_bytes`] 的结果。末尾不足一列的残片丢弃。
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let mut cache = Self::default();
        for r in bytes.chunks_exact(16) {
            let n = |i: usize| i32::from_le_bytes([r[i], r[i + 1], r[i + 2], r[i + 3]]);
            let col = Column {
                height: n(8),
                color: [r[12], r[13], r[14]],
                water: r[15],
            };
            cache.cols.insert((n(0), n(4)), col);
        }
        cache
    }

    /// 清空缓存。
    pub fn clear(&mut self) {
        self.cols.clear();
        self.cursor = 0;
    }

    /// 以 `(cx, cz)` 为中心、半径 `radius` 的方形里，从游标处起刷新最多 `budget` 列。
    /// 反复调用会绕着整个方形一圈圈刷新，没加载的列保留旧记录。返回本次改动的列数。
    pub fn scan(
        &mut self,
        src: &dyn MapSource,
        center: (i32, i32),
        near_y: i32,
        radius: i32,
        budget: usize,
    ) -> usize {
        let side = (radius * 2 + 1) as usize;
        let total = side * side;
        let mut changed = 0;
        for _ in 0..budget.min(total) {
            let i = self.cursor % total;
            self.cursor = (self.cursor + 1) % total;
            let x = center.0 - radius + (i % side) as i32;
            let z = center.1 - radius + (i / side) as i32;
            if let Some(col) = src.column(x, z, near_y) {
                if self.cols.insert((x, z), col) != Some(col) {
                    changed += 1;
                }
            }
        }
        changed
    }
}
