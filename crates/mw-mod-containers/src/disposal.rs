//! 手动弃置的撤销记录。按坐标索引，时间由动作提供；不注册为可被管线访问的普通箱子。
use crate::wire::{len, slot, Reader};
use mw_items::ItemRegistry;
use mw_logistics::{logistics_misc_later::DisposalBin, Stack};
use mw_runtime::action::ResKey;
use std::{collections::BTreeMap, sync::Arc};

pub use mw_logistics::logistics_misc_later::{BIN_RECOVER_MAX, BIN_RECOVER_MS};

/// 独立的维度存档域，不改变箱子格式。
pub const DISPOSAL_STATE: &str = "disposals";
/// 对应的实心方块。
pub const BIN_BLOCK: &str = "base:disposal_bin";

/// 只接受游戏中已有的两种满桶，一桶一千毫升。
pub const SINK_BLOCK: &str = "base:disposal_sink";
const BUCKET_ML: u32 = 1_000;
/// 摘要和存档中的槽号按水、熔岩固定排列，与运行时注册顺序无关。
pub fn fluid(key: &str) -> Option<usize> {
    ["bucket_water", "bucket_lava"]
        .iter()
        .position(|&k| k == key)
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    at: u64,
    key: ResKey,
    count: u32,
}

impl Entry {
    fn fresh(&self, now: u64) -> bool {
        now >= self.at && now - self.at < BIN_RECOVER_MS
    }
}

/// 一个弃置点。查询和动作快照共享不可变的最近记录。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Disposal {
    recent: Arc<[Entry]>,
    lost: [u64; 2],
}

impl Disposal {
    /// 当前有液体统计的点不允许混作弃物槽。
    pub fn is_sink(&self) -> bool {
        self.lost != [0; 2]
    }

    /// 倒入一桶。规则给出计入的毫升数，撤销队列以物品键保留液体种类和附加数据。
    pub fn pour(&mut self, at: u64, key: ResKey) -> Result<(), &'static str> {
        let i = fluid(&key.item).ok_or("只接受满桶")?;
        let mut sink = mw_logistics::logistics_misc_later::DisposalSink::default();
        sink.pour(i as u32, BUCKET_ML, true).map_err(|_| "未确认")?;
        let n = self.lost[i]
            .checked_add(sink.lost_ml())
            .ok_or("弃液量溢出")?;
        self.append(at, key, 1)?;
        self.lost[i] = n;
        Ok(())
    }

    /// 只退回有效记录，过期和被挤出队列的液体仍计入净销毁量。
    pub fn refill(&mut self, now: u64) -> Result<Vec<ResKey>, &'static str> {
        let mut out = Vec::new();
        for (key, _) in self.recover(now) {
            let i = fluid(&key.item).ok_or("液体无效")?;
            self.lost[i] = self.lost[i]
                .checked_sub(u64::from(BUCKET_ML))
                .ok_or("弃液量不足")?;
            out.push(key);
        }
        Ok(out)
    }

    /// 追加一次已经确认的整堆投入，淘汰最早的一堆。只检查本点的至多十条记录。
    pub fn append(&mut self, at: u64, key: ResKey, count: u32) -> Result<(), &'static str> {
        if count == 0 || self.recent.last().is_some_and(|e| e.at > at) {
            return Err("弃置时间倒退或空堆");
        }
        let start = self.recent.len().saturating_sub(BIN_RECOVER_MAX - 1);
        let mut recent: Vec<_> = self.recent[start..]
            .iter()
            .filter(|e| e.fresh(at))
            .cloned()
            .collect();
        recent.push(Entry { at, key, count });
        self.recent = recent.into();
        Ok(())
    }

    /// 规则层的临时物品号只指向当前记录，保留同种物品不同的完整附加数据。
    pub fn recover(&mut self, now: u64) -> Vec<(ResKey, u32)> {
        let mut bin = DisposalBin::default();
        for (i, e) in self.recent.iter().enumerate().filter(|(_, e)| e.at <= now) {
            let stack = Stack {
                item: i as u32,
                count: e.count,
            };
            bin.dispose(e.at, stack, true).expect("已经确认");
        }
        let result = bin
            .recover(now)
            .into_iter()
            .map(|s| (self.recent[s.item as usize].key.clone(), s.count))
            .collect();
        self.recent = Arc::default();
        result
    }

    /// 玩家可见的摘要。过期在读取时立即生效，无需每帧遍历全部弃置点。
    pub fn summary(&self, now: u64) -> DisposalSummary {
        DisposalSummary {
            lost: self.lost,
            stacks: self.recent.iter().filter(|e| e.fresh(now)).count() as u8,
        }
    }

    pub(crate) fn encode(&self, out: &mut Vec<u8>) -> Result<(), String> {
        // 原有弃物槽的长度为 0 到 10。高位标识有两种液体的净损耗。
        out.push(self.recent.len() as u8 | if self.is_sink() { 128 } else { 0 });
        if self.is_sink() {
            for ml in self.lost {
                out.extend(ml.to_le_bytes());
            }
        }
        for e in self.recent.iter() {
            out.extend(e.at.to_le_bytes());
            slot(out, &Some((e.key.clone(), e.count)))?;
        }
        Ok(())
    }

    pub(crate) fn read(r: &mut Reader<'_>) -> Result<Self, String> {
        let flags = r.take(1)?[0];
        let n = usize::from(flags & 127);
        let mut lost = [0; 2];
        let mut remaining = [0; 2];
        if flags & 128 != 0 {
            lost = [r.time()?, r.time()?];
            if lost == [0; 2] || lost.iter().any(|v| v % u64::from(BUCKET_ML) != 0) {
                return Err("弃液量无效".into());
            }
            remaining = lost;
        }
        if n > BIN_RECOVER_MAX {
            return Err("超出弃置记录上限".into());
        }
        let mut entries = Vec::with_capacity(n);
        let mut last = 0;
        for _ in 0..n {
            let at = r.time()?;
            if at < last {
                return Err("弃置记录时间乱序".into());
            }
            last = at;
            let (key, count) = r.slot()?.ok_or("弃置记录不允许空堆")?;
            if flags & 128 != 0 {
                let i = fluid(&key.item).ok_or("液体无效")?;
                if count != 1 {
                    return Err("弃液记录必须为一桶".into());
                }
                remaining[i] = remaining[i]
                    .checked_sub(u64::from(BUCKET_ML))
                    .ok_or("弃液量不足")?;
            }
            entries.push(Entry { at, key, count });
        }
        Ok(Self {
            recent: entries.into(),
            lost,
        })
    }
}

/// 窗口只需要服务端判定的有效堆数，不发物品私有数据和完整存档。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DisposalSummary {
    /// 可撤销的堆数。
    pub stacks: u8,
    /// 净销毁量，按水、熔岩排列，单位毫升。
    pub lost: [u64; 2],
}

impl DisposalSummary {
    /// 装入单格容器查询。
    pub fn encode(self) -> Vec<u8> {
        let mut out = b"DSQ1".to_vec();
        out.push(self.stacks);
        if self.lost != [0; 2] {
            for ml in self.lost {
                out.extend(ml.to_le_bytes());
            }
        }
        out
    }

    /// 严格解析窗口摘要。
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let (&stacks, tail) = bytes.strip_prefix(b"DSQ1")?.split_first()?;
        let lost = match tail.len() {
            0 => [0; 2],
            16 => [
                u64::from_le_bytes(tail[..8].try_into().ok()?),
                u64::from_le_bytes(tail[8..].try_into().ok()?),
            ],
            _ => return None,
        };
        (usize::from(stacks) <= BIN_RECOVER_MAX).then_some(Self { stacks, lost })
    }
}

/// 只保存有内容的坐标，按坐标升序编码。
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Disposals(BTreeMap<[i32; 3], Disposal>);

impl Disposals {
    /// 无记录时无需在存档中建立此域。
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// 单点快照，不复制其他坐标。
    pub fn get(&self, pos: [i32; 3]) -> Option<&Disposal> {
        self.0.get(&pos)
    }

    /// 替换、清空或移除单点。
    pub fn set(&mut self, pos: [i32; 3], site: Option<Disposal>) {
        if let Some(site) = site.filter(|s| !s.recent.is_empty() || s.is_sink()) {
            self.0.insert(pos, site);
        } else {
            self.0.remove(&pos);
        }
    }

    /// 独立版本的伴随域。
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        let mut out = vec![1];
        out.extend(len(self.0.len())?);
        for (pos, site) in &self.0 {
            for x in pos {
                out.extend(x.to_le_bytes());
            }
            site.encode(&mut out)?;
        }
        Ok(out)
    }

    /// 严格读档，拒绝重复位置和不认识的物品。
    pub fn decode(bytes: &[u8], items: &ItemRegistry) -> Result<Self, String> {
        let mut r = Reader(bytes);
        if r.take(1)? != [1] {
            return Err("未知的弃置记录版本".into());
        }
        let mut out = Self::default();
        for _ in 0..r.word()? {
            let pos = r.pos()?;
            let d = Disposal::read(&mut r)?;
            if (!d.is_sink() && d.recent.is_empty())
                || d.recent.iter().any(|e| items.id(&e.key.item).is_none())
            {
                return Err(format!("弃置记录 {pos:?} 为空或物品缺失"));
            }
            if out.0.insert(pos, d).is_some() {
                return Err("重复的弃置坐标".into());
            }
        }
        r.finish()?;
        Ok(out)
    }
}
