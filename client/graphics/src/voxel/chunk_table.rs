//! 已上传区块的稠密表：每个区块占一个槽位，槽位号就是它在 `origins` 缓冲里的下标。
//!
//! 剔除要逐帧走完全部区块，所以原点连续存放。删除时用末尾的区块补空位，
//! 只有变动过的槽位需要重写显存。两个版本号供上层判断能沿用上一帧的哪些结果。
use super::arena::Slice;
use super::facing::FaceGroups;
use mw_scene::voxel::lamps::Lamp;
use std::collections::HashMap;
use std::ops::Range;

/// 相隔不到这么多槽位（每个 16 字节）的两段并成一次写入，比多调一次写缓冲便宜。
const MERGE_GAP: usize = 64;

/// 一个区块在大缓冲里的两段网格。
#[derive(Default)]
pub(super) struct GpuChunk {
    pub revision: u64,
    pub opaque: Option<Slice>,
    /// `opaque` 按面朝向的分组。
    pub faces: FaceGroups,
    pub translucent: Option<Slice>,
    /// `translucent` 里都有些什么。
    pub sheets: Sheets,
    /// 区块里的灯，见 `lamp_maps`。
    pub lamps: Vec<Lamp>,
}

/// 半透明的面分两种，各有自己的通道，没有的那种整步跳过。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Sheets {
    /// 冰和玻璃。
    pub clear: bool,
    /// 水。发光的液体算在上一种里。
    pub wet: bool,
}

impl Sheets {
    pub fn or(self, other: Self) -> Self {
        Self {
            clear: self.clear || other.clear,
            wet: self.wet || other.wet,
        }
    }
}

#[derive(Default)]
pub(super) struct ChunkTable {
    index: HashMap<[i32; 3], u32>,
    keys: Vec<[i32; 3]>,
    origins: Vec<[f32; 4]>,
    chunks: Vec<GpuChunk>,
    version: u64,
    layout: u64,
    /// 原点变过的槽位，可能重复。
    dirty: Vec<u32>,
}

impl ChunkTable {
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// 内容版本：增、删、换网格都会改变它。
    pub fn version(&self) -> u64 {
        self.version
    }

    /// 槽位版本：只在增删区块时改变，原位换网格不影响。
    pub fn layout(&self) -> u64 {
        self.layout
    }

    pub fn get(&self, key: &[i32; 3]) -> Option<&GpuChunk> {
        self.index.get(key).map(|&i| &self.chunks[i as usize])
    }

    /// 槽位顺序的区块坐标。
    pub fn keys(&self) -> &[[i32; 3]] {
        &self.keys
    }

    /// 槽位顺序的区块最小角（xyz，末位补零），与显存里的 `origins` 逐项对应。
    pub fn origins(&self) -> &[[f32; 4]] {
        &self.origins
    }

    pub fn chunk(&self, slot: u32) -> &GpuChunk {
        &self.chunks[slot as usize]
    }

    /// 放入区块；已有同坐标的就原位替换，槽位不变。旧网格的区间由调用方先归还。
    pub fn insert(&mut self, key: [i32; 3], chunk: GpuChunk) {
        self.version += 1;
        if let Some(&slot) = self.index.get(&key) {
            self.chunks[slot as usize] = chunk;
            return;
        }
        self.layout += 1;
        let slot = self.keys.len();
        let o = key.map(|v| (i64::from(v) * 16) as f32);
        self.index.insert(key, slot as u32);
        self.keys.push(key);
        self.origins.push([o[0], o[1], o[2], 0.]);
        self.chunks.push(chunk);
        self.dirty.push(slot as u32);
    }

    /// 取出区块，由末尾的区块补上空位。
    pub fn remove(&mut self, key: &[i32; 3]) -> Option<GpuChunk> {
        let slot = self.index.remove(key)? as usize;
        self.version += 1;
        self.layout += 1;
        self.keys.swap_remove(slot);
        self.origins.swap_remove(slot);
        let chunk = self.chunks.swap_remove(slot);
        if let Some(moved) = self.keys.get(slot) {
            self.index.insert(*moved, slot as u32);
            self.dirty.push(slot as u32);
        }
        Some(chunk)
    }

    /// 换渲染原点：区块坐标减去 `chunks`（x、z）；超出本地 `i32` 范围的区块取出交由调用方释放。
    pub fn shift(&mut self, [x, z]: [i64; 2]) -> Vec<GpuChunk> {
        self.version += 1;
        self.layout += 1;
        self.index.clear();
        let mut dropped = Vec::new();
        let mut slot = 0;
        while slot < self.keys.len() {
            let key = self.keys[slot];
            let shifted = (|| -> Option<[i32; 3]> {
                Some([
                    i32::try_from(i64::from(key[0]).checked_sub(x)?).ok()?,
                    key[1],
                    i32::try_from(i64::from(key[2]).checked_sub(z)?).ok()?,
                ])
            })();
            let Some(next) = shifted else {
                self.keys.swap_remove(slot);
                self.origins.swap_remove(slot);
                dropped.push(self.chunks.swap_remove(slot));
                continue;
            };
            self.keys[slot] = next;
            let o = next.map(|v| (i64::from(v) * 16) as f32);
            self.origins[slot] = [o[0], o[1], o[2], 0.];
            self.index.insert(next, slot as u32);
            slot += 1;
        }
        self.dirty.extend(0..self.keys.len() as u32);
        dropped
    }

    /// 取走自上次以来原点变过的槽位，合成从小到大、互不相接的几段。
    ///
    /// 流式加载时卸载改前面的槽位、加载写在末尾，合成一段会把中间没变的也重写一遍。
    pub fn take_dirty(&mut self) -> Vec<Range<usize>> {
        let mut out: Vec<Range<usize>> = Vec::new();
        self.dirty.sort_unstable();
        for slot in self.dirty.drain(..).map(|s| s as usize) {
            if slot >= self.keys.len() {
                break;
            }
            match out.last_mut() {
                Some(last) if slot < last.end + MERGE_GAP => last.end = slot + 1,
                _ => out.push(slot..slot + 1),
            }
        }
        out
    }
}
