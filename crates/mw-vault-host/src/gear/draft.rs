//! 盘卡操作里携带的编码摆放，只认物品登记键。

use crate::PatternDraft;
use mw_items::ItemRegistry;

/// 按物品登记键描述的编码摆放。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DraftNames {
    /// 加工模式。
    pub processing: bool,
    /// 九个输入格。
    pub inputs: [Option<(String, u32)>; 9],
    /// 加工模式的产物。
    pub outputs: [Option<(String, u32)>; 3],
}

impl DraftNames {
    pub(super) fn resolve(&self, items: &ItemRegistry) -> Option<PatternDraft> {
        let cell = |c: &Option<(String, u32)>| match c {
            None => Some(None),
            Some((name, n)) => items.id(name).map(|id| Some((id.0, *n))),
        };
        let mut out = PatternDraft {
            processing: self.processing,
            ..PatternDraft::default()
        };
        for (to, from) in out.inputs.iter_mut().zip(&self.inputs) {
            *to = cell(from)?;
        }
        for (to, from) in out.outputs.iter_mut().zip(&self.outputs) {
            *to = cell(from)?;
        }
        Some(out)
    }
}
