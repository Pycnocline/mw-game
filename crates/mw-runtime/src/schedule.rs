//! 系统依赖只在装配时解析。相同阶段内按稳定名称选出所有可同时运行的系统。
use crate::system::Node;
use crate::{BuildError, Stage};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) struct Batch {
    pub stage: Stage,
    pub nodes: Vec<Node>,
}

type Name = &'static str;
type Edges = BTreeMap<Name, BTreeSet<Name>>;
fn overlap(a: &[Name], b: &[Name]) -> bool {
    a.iter().any(|key| b.contains(key))
}

fn batch_names(nodes: &BTreeMap<Name, Node>) -> Result<Vec<Vec<Name>>, BuildError> {
    let mut before = Edges::new();
    for (&name, n) in nodes {
        let deps = before.entry(name).or_default();
        for &d in &n.after {
            let source = nodes
                .get(d)
                .ok_or_else(|| BuildError::MissingAfter(d.into()))?;
            if source.stage > n.stage {
                return Err(BuildError::Cycle(vec![name.into(), d.into()]));
            }
            deps.insert(d);
        }
        for (&other, p) in nodes {
            if other == name {
                continue;
            }
            if p.stage > n.stage && overlap(&n.reads, &p.writes) {
                return Err(BuildError::Cycle(vec![name.into(), other.into()]));
            }
            if p.stage < n.stage || (p.stage == n.stage && overlap(&n.reads, &p.writes)) {
                deps.insert(other);
            }
        }
    }
    let mut ancestors = Edges::new();
    let mut batches = Vec::new();
    while !before.is_empty() {
        let ready: Vec<_> = before
            .iter()
            .filter(|(_, ds)| ds.iter().all(|d| ancestors.contains_key(d)))
            .map(|(&name, _)| name)
            .collect();
        if ready.is_empty() {
            return Err(BuildError::Cycle(
                before.keys().map(|s| s.to_string()).collect(),
            ));
        }
        for &name in &ready {
            let mut all = before.remove(name).unwrap();
            for dep in all.clone() {
                all.extend(&ancestors[dep]);
            }
            for &other in ancestors.keys() {
                if !all.contains(other) && overlap(&nodes[name].writes, &nodes[other].writes) {
                    return Err(BuildError::Conflict { a: other, b: name });
                }
            }
            ancestors.insert(name, all);
        }
        batches.push(ready);
    }
    Ok(batches)
}

pub(crate) fn compile(mut nodes: BTreeMap<Name, Node>) -> Result<Vec<Batch>, BuildError> {
    let layers = batch_names(&nodes)?;
    Ok(layers
        .into_iter()
        .map(|names| Batch {
            stage: nodes[names[0]].stage,
            nodes: names
                .into_iter()
                .map(|n| nodes.remove(n).unwrap())
                .collect(),
        })
        .collect())
}
