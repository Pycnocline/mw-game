//! 研究台站点：登记析谐样本，样本谐谱合计够了就确认解锁研究项，随方块独立存档。
//!
//! 规则全在 `mw-magic::magic_essence_research_1::Research`，这里只做宿主：命令、需求表、视图与存档。
//! 站点命令（宿主发 `<操作> x y z <参数>`）：
//! - `register 物品标识 谐质 数量 …`：登记一件物品的谐谱样本，新样本输出 1，重复输出 0；
//! - `unlock 研究项`：按 [`RESEARCH_NEEDS`] 的需求确认解锁，样本不够时错误里带缺口。
//!
//! 样本与解锁归这一台研究台所有（暂定，规则写“团队共享”，要共享需换成自写系统，见 Issue #1607）。
//! 站点不随时间变化，永不唤醒。拆除时样本随台消失，回执 `samples:数量`。

use crate::research_codec::{decode_research, encode_research};
use crate::tuning::{MAX_SAMPLES, RESEARCH_NEEDS};
use mw_magic::magic_essence_research_1::Research;
use mw_magic::{Essence, Spectrum};
use mw_runtime::sites::Site;
use std::collections::BTreeSet;
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const RESEARCH_ID: &str = "base:research_store";

/// 研究台的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResearchView {
    /// 已登记的样本数。
    pub samples: usize,
    /// 样本谐谱合计。
    pub total: Spectrum,
    /// 已解锁的研究项，升序。
    pub unlocked: BTreeSet<String>,
}

/// 一台研究台。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResearchDesk {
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

impl Site for ResearchDesk {
    const ID: &'static str = RESEARCH_ID;
    type View = ResearchView;

    fn place(args: &[&str]) -> Result<Self, String> {
        if !args.is_empty() {
            return Err("研究台不带放置参数".into());
        }
        Ok(Self {
            research: Research::default(),
        })
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("register", [item, words @ ..]) => {
                if !mw_runtime::valid_id(item) {
                    return Err("物品标识无效".into());
                }
                let spectrum = parse_spectrum(words)?;
                let known = self.research.samples().contains_key(*item);
                if !known && self.research.sample_count() >= MAX_SAMPLES {
                    return Err(format!("样本已满（最多 {MAX_SAMPLES} 件）"));
                }
                let fresh = self.research.register(item, spectrum);
                Ok(vec![u8::from(fresh)])
            }
            ("unlock", [id]) => {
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

    fn dismantle(&mut self, _: Option<u64>) -> Result<Vec<u8>, String> {
        Ok(format!("samples:{}", self.research.sample_count()).into_bytes())
    }

    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        None
    }

    fn advance(&mut self, _: u64, _: u64, _: u64) -> bool {
        false
    }

    fn view(&self) -> ResearchView {
        ResearchView {
            samples: self.research.sample_count(),
            total: self.research.total(),
            unlocked: self.research.unlocked().clone(),
        }
    }

    fn encode(&self) -> Vec<u8> {
        encode_research(&self.research)
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        decode_research(bytes).map(|research| Self { research })
    }
}
