use crate::graph::{GraphError, Research, ResearchGraph};
use std::collections::BTreeMap;

fn id(field: &str, line: usize) -> Result<String, GraphError> {
    if field.is_empty()
        || field == "-"
        || field.contains(',')
        || field.contains(char::is_whitespace)
    {
        Err(GraphError::Parse {
            line,
            why: "invalid id",
        })
    } else {
        Ok(field.into())
    }
}

fn list(field: &str, line: usize) -> Result<Vec<String>, GraphError> {
    if field == "-" {
        return Ok(Vec::new());
    }
    let mut ids = field
        .split(',')
        .map(|s| id(s.trim(), line))
        .collect::<Result<Vec<_>, _>>()?;
    ids.sort();
    ids.dedup();
    Ok(ids)
}

fn entry(raw: &str, line: usize) -> Result<Research, GraphError> {
    let fields: Vec<_> = raw.split('|').map(str::trim).collect();
    let error = |why| GraphError::Parse { line, why };
    let &[key, name, cost, sample, req, unlocks, tier] = fields.as_slice() else {
        return Err(error("expected 7 fields"));
    };
    let key = id(key, line)?;
    if name.is_empty() {
        return Err(error("missing name"));
    }
    let cost = cost.parse::<u64>().map_err(|_| error("invalid cost"))?;
    if cost == 0 {
        return Err(GraphError::ZeroCost(key));
    }
    // Job.progress_milli must be able to represent every intermediate value.
    cost.checked_mul(1000)
        .ok_or(error("cost exceeds milli-compute range"))?;
    Ok(Research {
        id: key,
        name: name.into(),
        cost,
        sample: (sample != "-").then(|| id(sample, line)).transpose()?,
        requires: list(req, line)?,
        unlocks: list(unlocks, line)?,
        min_tier: tier.parse().map_err(|_| error("invalid tier"))?,
    })
}

impl ResearchGraph {
    pub fn parse(text: &str) -> Result<Self, GraphError> {
        let mut nodes = BTreeMap::new();
        let mut unlocks = BTreeMap::new();
        for (i, raw) in text.lines().map(str::trim).enumerate() {
            if raw.is_empty() || raw.starts_with('#') {
                continue;
            }
            let line = i + 1;
            let node = entry(raw, line)?;
            if nodes.contains_key(&node.id) {
                return Err(GraphError::DuplicateId(node.id));
            }
            for key in &node.unlocks {
                if unlocks.insert(key.clone(), node.id.clone()).is_some() {
                    return Err(GraphError::Parse {
                        line,
                        why: "ambiguous unlock",
                    });
                }
            }
            nodes.insert(node.id.clone(), node);
        }
        let levels = crate::layers::build(&nodes)?;
        Ok(Self {
            nodes,
            unlocks,
            levels,
        })
    }
}
