//! 团队研究：登记析谐样本，样本谐谱合计够了就确认解锁研究项。整个世界（团队）共享一份。
//!
//! 规则全在 `mw-magic::magic_essence_research_1::Research`，这里只做宿主：命令、需求表、视图与存档。
//! 系统命令（任何研究台或研究窗口都发给同一个系统，不带坐标）：
//! - `register 物品标识 谐质 数量 …`：登记一件物品的谐谱样本，新样本输出 1，重复输出 0；
//! - `unlock 研究项`：按 [`RESEARCH_NEEDS`] 的需求确认解锁，样本不够时错误里带缺口。
//!
//! 系统不随时间变化，永不唤醒。研究台方块只是入口，拆掉它不会丢失研究进度。
//! 对象的可用性按 [`TeamResearch::missing`] 判断：传入对象需要的研究项，返回尚未解锁的。

use crate::research_codec::{decode_research, encode_research};
use crate::tuning::{MAX_SAMPLES, RESEARCH_NEEDS};
use mw_magic::magic_essence_research_1::Research;
use mw_magic::{Essence, Spectrum};
use mw_runtime::{Context, System, Wake};

/// 系统与存档域标识。
pub const RESEARCH_ID: &str = "base:research_store";

/// 团队的研究进度，同时是对宿主开放的只读快照。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TeamResearch {
    pub(crate) research: Research,
}

/// 把 `谐质 数量 …` 解析成谐谱，数量不得为零，谐质不得重复。
pub(crate) fn parse_spectrum(words: &[&str]) -> Result<Spectrum, String> {
    if words.is_empty() || words.len() % 2 != 0 {
        return Err("成分不完整".into());
    }
    let mut s = Spectrum::default();
    for pair in words.chunks_exact(2) {
        let e = Essence::from_key(pair[0]).ok_or_else(|| format!("未知谐质 {}", pair[0]))?;
        let n: u32 = pair[1].parse().map_err(|_| "数字无效".to_owned())?;
        if n == 0 || s[e] > 0 {
            return Err("数量为零或谐质重复".into());
        }
        s[e] = n;
    }
    Ok(s)
}

/// 研究项的需求谱，未登记的研究项为 `None`。
pub fn research_need(id: &str) -> Option<Spectrum> {
    let (_, parts) = RESEARCH_NEEDS.iter().find(|(r, _)| *r == id)?;
    let words: Vec<String> = parts
        .iter()
        .flat_map(|(k, n)| [(*k).to_owned(), n.to_string()])
        .collect();
    parse_spectrum(&words.iter().map(String::as_str).collect::<Vec<_>>()).ok()
}

impl TeamResearch {
    /// 已登记的样本数。
    pub fn samples(&self) -> usize {
        self.research.sample_count()
    }

    /// 样本谐谱合计。
    pub fn total(&self) -> Spectrum {
        self.research.total()
    }

    /// 样本谐谱合计里数量不为零的（谐质，数量）。
    pub fn total_parts(&self) -> Vec<(&'static str, u32)> {
        let total = self.research.total();
        Essence::ALL
            .iter()
            .filter(|&&e| total[e] > 0)
            .map(|&e| (e.key(), total[e]))
            .collect()
    }

    /// 解锁 `id` 还缺的（谐质，数量），够了为空；未知研究项为 `None`。
    pub fn shortfall(&self, id: &str) -> Option<Vec<(&'static str, u32)>> {
        let (_, parts) = RESEARCH_NEEDS.iter().find(|(r, _)| *r == id)?;
        let total = self.research.total();
        Some(
            parts
                .iter()
                .filter_map(|&(key, need)| {
                    let have = total[Essence::from_key(key)?];
                    (need > have).then(|| (key, need - have))
                })
                .collect(),
        )
    }

    /// 研究项是否已解锁。
    pub fn is_unlocked(&self, id: &str) -> bool {
        self.research.is_unlocked(id)
    }

    /// 对象需要的研究项里尚未解锁的，升序去重。空表示可用。
    pub fn missing<'a>(&self, requires: &[&'a str]) -> Vec<&'a str> {
        let mut m: Vec<&str> = requires
            .iter()
            .copied()
            .filter(|r| !self.is_unlocked(r))
            .collect();
        m.sort_unstable();
        m.dedup();
        m
    }

    /// 对象（物品或方块标识）尚缺的研究项，空表示可用；不受研究限制的对象恒可用。
    pub fn locked_for(&self, object: &str) -> Vec<&'static str> {
        let need = crate::gates::required_research(object);
        let refs: Vec<&str> = need.clone();
        let missing = self.missing(&refs);
        need.into_iter().filter(|r| missing.contains(r)).collect()
    }

    fn apply(&mut self, text: &str) -> Result<Vec<u8>, String> {
        let words: Vec<_> = text.split_ascii_whitespace().collect();
        match words.as_slice() {
            ["register", item, rest @ ..] => {
                if !mw_runtime::valid_id(item) {
                    return Err("物品标识无效".into());
                }
                let spectrum = parse_spectrum(rest)?;
                let known = self.research.samples().contains_key(*item);
                if !known && self.research.sample_count() >= MAX_SAMPLES {
                    return Err(format!("样本已满（最多 {MAX_SAMPLES} 件）"));
                }
                Ok(vec![u8::from(self.research.register(item, spectrum))])
            }
            ["unlock", id] => {
                let need = research_need(id).ok_or("未知研究项")?;
                self.research.unlock(id, &need).map_err(|miss| {
                    let list: Vec<String> = miss
                        .iter()
                        .map(|(e, n)| format!("{}={n}", e.key()))
                        .collect();
                    format!("缺口：{}", list.join(","))
                })?;
                Ok(Vec::new())
            }
            _ => Err("不认识的操作或参数".into()),
        }
    }
}

impl System for TeamResearch {
    type Snapshot = Self;
    fn name(&self) -> &'static str {
        RESEARCH_ID
    }
    fn first_wake(&self) -> Wake {
        Wake::Idle
    }
    fn command(&mut self, _: u64, bytes: &[u8]) -> Result<Vec<u8>, String> {
        self.apply(std::str::from_utf8(bytes).map_err(|_| "研究命令须为 UTF-8")?)
    }
    fn tick(&mut self, _: &mut Context<'_>) -> Wake {
        Wake::Idle
    }
    fn snapshot(&self) -> Self {
        self.clone()
    }
    fn save(&self) -> Vec<u8> {
        encode_research(&self.research)
    }
    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != self.version() {
            return Err("未知研究版本".into());
        }
        decode_research(bytes).map(|research| Self { research })
    }
}
