//! 自动谐工作台：按样板的谐质需求向终端网络下单，缺项暂停并给出缺口与析谐建议。
//!
//! `set need 谐质 数量 …` 定样板需求，`set batch 批次` 下一单；每个整秒尝试整批预留，
//! 预留到手后等供给口领走，领完记一次完成。`set pattern 物品 谐质 数量 …` 加析谐样板，
//! `set scrap 物品 件数` 记废料库存；缺料时视图给出该析哪些废料。产物制作由物品侧接线。

use crate::store_codec::parse_kind;
use mw_magic::magic_essence_network_storage::{Amounts, Network};
use mw_magic::magic_essence_network_storage_later::{
    plan_extract, AutoBench, BenchState, ExtractPattern,
};
use mw_runtime::sites::parse;
use mw_runtime::BlockPos;
use std::collections::BTreeMap;

/// 工作台当前状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum BenchStage {
    /// 没有待办批次。
    #[default]
    Idle,
    /// 缺项暂停，附缺口（空缺口表示批次号已被占用）。
    Paused(Amounts),
    /// 已预留，等供给口领取。
    Ready,
}

/// 一台自动谐工作台的全部状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bench {
    pub(crate) link: Option<BlockPos>,
    pub(crate) need: Amounts,
    pub(crate) batch: Option<u32>,
    pub(crate) stage: BenchStage,
    pub(crate) done: u32,
    pub(crate) patterns: Vec<ExtractPattern>,
    pub(crate) scrap: BTreeMap<String, u32>,
}

fn amounts(args: &[&str]) -> Result<Amounts, String> {
    if args.is_empty() || args.len() % 2 != 0 {
        return Err("需要成对的谐质与数量".into());
    }
    let mut a = Amounts::new();
    for p in args.chunks_exact(2) {
        let n: u32 = parse(p[1])?;
        if n == 0 || a.insert(parse_kind(p[0])?, n).is_some() {
            return Err("数量为零或谐质重复".into());
        }
    }
    Ok(a)
}

impl Bench {
    /// 终端拆了：预留跟着网络一起没了，在办批次作废。
    pub(crate) fn reset(&mut self) {
        self.batch = None;
        self.stage = BenchStage::Idle;
    }

    /// 拆除回执：已预留未领的批次号，可用供给口 `set batch` 领走。
    pub(crate) fn receipt(&self) -> Vec<u8> {
        match (&self.stage, self.batch) {
            (BenchStage::Ready, Some(b)) => format!("batch:{b}").into_bytes(),
            _ => Vec::new(),
        }
    }

    pub(crate) fn edit(&mut self, op: &str, args: &[&str]) -> Result<(), String> {
        if op != "set" {
            return Err("工作台只有 set".into());
        }
        match args {
            ["need", rest @ ..] if self.batch.is_none() => self.need = amounts(rest)?,
            ["batch", b] if self.batch.is_none() => {
                if self.need.is_empty() {
                    return Err("还没有样板需求".into());
                }
                self.batch = Some(parse(b)?);
            }
            ["need" | "batch", ..] => return Err("还有批次在办".into()),
            ["pattern", item, rest @ ..] => {
                let yields = amounts(rest)?;
                let item = (*item).to_owned();
                self.patterns.retain(|p| p.item != item);
                self.patterns.push(ExtractPattern { item, yields });
            }
            ["scrap", item, n] => {
                self.scrap.insert((*item).to_owned(), parse(n)?);
            }
            _ => return Err("不认识的设置".into()),
        }
        Ok(())
    }

    /// 缺料时该析哪些废料（物品、件数）与析完仍缺的量。
    pub(crate) fn extract_plan(&self) -> (Vec<(String, u32)>, Amounts) {
        match &self.stage {
            BenchStage::Paused(miss) => plan_extract(miss, &self.patterns, &self.scrap),
            _ => Default::default(),
        }
    }

    /// 结算一个整秒，返回状态是否变了。
    pub(crate) fn step(&mut self, net: &mut Network) -> bool {
        let Some(batch) = self.batch else {
            return false;
        };
        let next = if self.stage == BenchStage::Ready {
            if net.reservations().contains_key(&batch) {
                return false;
            }
            self.done = self.done.saturating_add(1);
            self.batch = None;
            BenchStage::Idle
        } else {
            match AutoBench::new(self.need.clone()).try_batch(net, batch) {
                BenchState::Ready => BenchStage::Ready,
                BenchState::Paused(miss) => BenchStage::Paused(miss),
            }
        };
        let changed = next != self.stage;
        self.stage = next;
        changed
    }
}
