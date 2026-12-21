//! 任务前置关系：“任一满足”与“全部满足”两种，可被指南页读取。

use super::LaterTask;
use crate::DataError;
use std::collections::{BTreeMap, BTreeSet};

/// 前置模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrereqMode {
    /// 任一前置完成即可。
    Any,
    /// 全部前置完成才行。
    All,
}

/// 一个任务的前置：模式加前置任务标识。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prereq {
    /// 模式。
    pub mode: PrereqMode,
    /// 前置任务标识。
    pub ids: Vec<String>,
}

impl Prereq {
    /// 用“某任务是否已满足”的判定函数检查前置。空前置视为满足。
    pub fn met(&self, satisfied: &dyn Fn(&str) -> bool) -> bool {
        match self.mode {
            PrereqMode::All => self.ids.iter().all(|i| satisfied(i)),
            PrereqMode::Any => self.ids.is_empty() || self.ids.iter().any(|i| satisfied(i)),
        }
    }
}

/// 指南页读取的先后关系：（前置任务，后续任务，模式），按任务顺序。
pub fn prereq_edges(tasks: &[LaterTask]) -> Vec<(String, String, PrereqMode)> {
    tasks
        .iter()
        .filter_map(|t| t.prereq.as_ref().map(|p| (t, p)))
        .flat_map(|(t, p)| {
            p.ids
                .iter()
                .map(move |from| (from.clone(), t.id.clone(), p.mode))
        })
        .collect()
}

/// 检查前置数据：任务标识唯一，前置指向已登记的任务，不能成环（含自己依赖自己）。
pub fn check_prereqs(tasks: &[LaterTask]) -> Vec<DataError> {
    let mut errors = Vec::new();
    let mut ids = BTreeSet::new();
    for t in tasks {
        if !ids.insert(t.id.as_str()) {
            errors.push(DataError(format!("任务 {} 标识重复", t.id)));
        }
    }
    let mut next: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for t in tasks {
        for from in t.prereq.iter().flat_map(|p| &p.ids) {
            if ids.contains(from.as_str()) {
                next.entry(from).or_default().push(&t.id);
            } else {
                errors.push(DataError(format!("任务 {} 的前置 {from} 不存在", t.id)));
            }
        }
    }
    // 沿“前置 → 后续”删去入度为 0 的点，剩下的都在环上。
    let mut indeg: BTreeMap<&str, usize> = ids.iter().map(|i| (*i, 0)).collect();
    for to in next.values().flatten() {
        *indeg.get_mut(to).unwrap() += 1;
    }
    let mut ready: Vec<&str> = indeg
        .iter()
        .filter(|(_, d)| **d == 0)
        .map(|(i, _)| *i)
        .collect();
    while let Some(n) = ready.pop() {
        indeg.remove(n);
        for to in next.get(n).into_iter().flatten() {
            if let Some(d) = indeg.get_mut(to) {
                *d -= 1;
                if *d == 0 {
                    ready.push(to);
                }
            }
        }
    }
    errors.extend(
        indeg
            .keys()
            .map(|i| DataError(format!("任务 {i} 的前置关系成环"))),
    );
    errors
}
