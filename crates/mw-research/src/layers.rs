use crate::{GraphError, Research};
use std::collections::BTreeMap;

pub(super) fn build(nodes: &BTreeMap<String, Research>) -> Result<Vec<Vec<String>>, GraphError> {
    let ids: Vec<_> = nodes.keys().cloned().collect();
    let index: BTreeMap<_, _> = ids.iter().enumerate().map(|(i, id)| (id, i)).collect();
    let mut edges = vec![Vec::new(); ids.len()];
    let mut degree = Vec::new();
    let mut ready = Vec::new();
    for (i, node) in nodes.values().enumerate() {
        degree.push(node.requires.len());
        if node.requires.is_empty() {
            ready.push(i);
        }
        for p in &node.requires {
            let &from = index.get(p).ok_or_else(|| GraphError::UnknownPrereq {
                id: node.id.clone(),
                prereq: p.clone(),
            })?;
            edges[from].push(i);
        }
    }
    let mut levels = Vec::new();
    let mut seen = 0;
    while !ready.is_empty() {
        ready.sort_unstable();
        seen += ready.len();
        levels.push(ready.iter().map(|&i| ids[i].clone()).collect());
        for i in std::mem::take(&mut ready) {
            for &j in &edges[i] {
                degree[j] -= 1;
                if degree[j] == 0 {
                    ready.push(j);
                }
            }
        }
    }
    if seen < nodes.len() {
        let cycle = witnesses(&edges, 1).remove(0);
        return Err(GraphError::Cycle(
            cycle.into_iter().map(|i| ids[i].clone()).collect(),
        ));
    }
    Ok(levels)
}

/// Iterative DFS keeps even very long chains off the call stack. A back edge
/// closes a real directed cycle, excluding any prefix outside the cycle.
pub(super) fn witnesses(edges: &[Vec<usize>], limit: usize) -> Vec<Vec<usize>> {
    let mut visited = vec![false; edges.len()];
    let mut position = vec![None; edges.len()];
    let mut paths = Vec::new();
    for root in 0..edges.len() {
        if visited[root] {
            continue;
        }
        visited[root] = true;
        position[root] = Some(0);
        let mut stack = vec![(root, 0)];
        while let Some((vertex, next)) = stack.last_mut() {
            let Some(&child) = edges[*vertex].get(*next) else {
                position[*vertex] = None;
                stack.pop();
                continue;
            };
            *next += 1;
            if let Some(at) = position[child] {
                let mut path: Vec<_> = stack[at..].iter().map(|&(i, _)| i).collect();
                let first = path.iter().enumerate().min_by_key(|(_, i)| *i).unwrap().0;
                path.rotate_left(first);
                paths.push(path);
                if paths.len() == limit {
                    break;
                }
            } else if !visited[child] {
                visited[child] = true;
                position[child] = Some(stack.len());
                stack.push((child, 0));
            }
        }
        if paths.len() == limit {
            break;
        }
    }
    paths.sort();
    paths.dedup();
    paths
}
