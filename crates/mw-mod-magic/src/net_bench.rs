//! 自动谐工作台：按样板的谐质需求向终端网络下单，缺项暂停并给出缺口与析谐建议。
//!
//! `set need 谐质 数量 …` 定样板需求，`set batch 批次` 下一单；每个整秒尝试整批预留，
//! 预留到手后等供给口领走。`set recipe 产物 件数 原料 件数 …` 加物品配方后，供给口要贴在台上送料
//! （`set bench`），谐质到齐再从 `set chest` 指定的箱子取料出货；没有配方时领完就记完成。`set pattern 物品 谐质 数量 …` 加析谐样板，
//! `set scrap 物品 件数` 记废料库存；缺料时视图给出该析哪些废料。

use crate::net_port::{receipt, sub, Side};
use crate::net_view::CraftOrder;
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
    /// 谐质到手，等箱子里料齐、放得下。
    Craft,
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
    /// 贴着的供给口送进来、还没用掉的谐质。
    pub(crate) held: Amounts,
    /// 取料出货的箱子。
    pub(crate) chest: Option<BlockPos>,
    /// 物品配方：（产物，件数）与各原料。没有配方时只记谐质。
    pub(crate) recipe: Option<Recipe>,
}

/// 工作台的物品配方。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recipe {
    pub(crate) output: (String, u32),
    pub(crate) inputs: Vec<(String, u32)>,
}

fn count(s: &str) -> Result<u32, String> {
    match parse(s)? {
        0 => Err("件数不能为零".into()),
        n => Ok(n),
    }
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
    /// 终端拆了：预留跟着网络一起没了，在办批次作废；谐质已到手的照常做完。
    pub(crate) fn reset(&mut self) {
        if self.stage != BenchStage::Craft {
            self.batch = None;
            self.stage = BenchStage::Idle;
        }
    }

    /// 拆除回执：已预留未领的批次号（可用供给口 `set batch` 领走）与手里的谐质。
    pub(crate) fn receipt(&self) -> Vec<u8> {
        let mut parts = Vec::new();
        if let (BenchStage::Ready, Some(b)) = (&self.stage, self.batch) {
            parts.push(format!("batch:{b}").into_bytes());
        }
        if !self.held.is_empty() {
            parts.push(receipt(&self.held));
        }
        parts.join(&b';')
    }

    /// 给贴着的供给口的对接面：只在等料时用本批次号。
    pub(crate) fn side(bench: &mut Self) -> Side<'_> {
        Side {
            cap: u32::MAX,
            single: false,
            batch: Some(bench.batch.filter(|_| bench.stage == BenchStage::Ready)),
            held: &mut bench.held,
        }
    }

    fn covered(&self) -> bool {
        self.need
            .iter()
            .all(|(k, n)| self.held.get(k).is_some_and(|h| h >= n))
    }

    fn finish(&mut self) {
        if self.covered() {
            for (&k, &n) in &self.need {
                sub(&mut self.held, k, n);
            }
        }
        self.done = self.done.saturating_add(1);
        self.batch = None;
        self.stage = BenchStage::Idle;
    }

    /// 宿主办完取料出货后的答复；批次不符或重复答复都拒绝。
    pub(crate) fn crafted(&mut self, batch: u32) -> Result<(), String> {
        if self.stage != BenchStage::Craft || self.batch != Some(batch) {
            return Err("没有这一单待办".into());
        }
        self.finish();
        Ok(())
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
            ["recipe", "none"] if self.batch.is_none() => self.recipe = None,
            ["recipe", out, n, rest @ ..] if self.batch.is_none() => {
                if rest.is_empty() || rest.len() % 2 != 0 {
                    return Err("配方要成对的原料与件数".into());
                }
                let mut inputs: Vec<(String, u32)> = Vec::new();
                for p in rest.chunks_exact(2) {
                    if inputs.iter().any(|i| i.0 == p[0]) {
                        return Err("原料重复".into());
                    }
                    inputs.push((p[0].to_owned(), count(p[1])?));
                }
                self.recipe = Some(Recipe {
                    output: ((*out).to_owned(), count(n)?),
                    inputs,
                });
            }
            ["need" | "batch" | "recipe", ..] => return Err("还有批次在办".into()),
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

    /// 料到手、配方与箱子都有时的待办单。
    pub(crate) fn order(&self) -> Option<CraftOrder> {
        let recipe = self.recipe.as_ref()?;
        (self.stage == BenchStage::Craft).then_some((
            self.chest?,
            recipe.inputs.clone(),
            recipe.output.clone(),
            self.batch?,
        ))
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
        let next = match self.stage {
            BenchStage::Craft => return false,
            BenchStage::Ready => {
                if net.reservations().contains_key(&batch) {
                    return false;
                }
                match (&self.recipe, self.covered()) {
                    (Some(_), true) => BenchStage::Craft,
                    // 别的供给口领走了这批料：这单作废，不出货。
                    (Some(_), false) => {
                        self.batch = None;
                        BenchStage::Idle
                    }
                    (None, _) => {
                        self.finish();
                        return true;
                    }
                }
            }
            _ => match AutoBench::new(self.need.clone()).try_batch(net, batch) {
                BenchState::Ready => BenchStage::Ready,
                BenchState::Paused(miss) => BenchStage::Paused(miss),
            },
        };
        let changed = next != self.stage;
        self.stage = next;
        changed
    }
}
