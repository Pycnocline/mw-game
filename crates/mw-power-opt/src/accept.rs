use crate::flow::{Network, State};
use crate::Options;
use mw_power::AllocInput;
use std::collections::BTreeSet;
use std::ops::Range;

pub(crate) fn select(i: &AllocInput, net: &Network, opts: &Options) -> State {
    let mut state = State::new(i, net);
    let prior: BTreeSet<_> = opts.hint.granted.iter().copied().collect();
    let mut start = 0;
    while start < i.loads.len() {
        let mut end = start + 1;
        if let Some(classes) = &opts.classes {
            while end < i.loads.len() && classes.0[start] == classes.0[end] {
                end += 1
            }
        }
        if end - start > 1 && end - start <= opts.exact_limit {
            state = exact(i, net, state, start..end, &prior);
            // Explain each rejected member against the chosen set, before
            // lower classes can consume any of the residual capacity.
            for j in start..end {
                if state.loads[j].granted == 0 {
                    if let Err(wait) = state.clone().reserve(i, net, j) {
                        state.loads[j].wait = wait;
                    }
                }
            }
        } else {
            let mut order: Vec<_> = (start..end).collect();
            order.sort_by_key(|&j| !prior.contains(&i.loads[j].id));
            for j in order {
                let mut trial = state.clone();
                match trial.reserve(i, net, j) {
                    Ok(()) => state = trial,
                    Err(wait) => state.loads[j].wait = wait,
                }
            }
        }
        start = end;
    }
    state
}

// Iterative branch-and-bound. Include-first traversal gives the earliest
// list of indices for equal scores. An infeasible prefix has no descendants.
fn exact(
    i: &AllocInput,
    net: &Network,
    state: State,
    group: Range<usize>,
    prior: &BTreeSet<usize>,
) -> State {
    let mut best = state.clone();
    let mut score = (0, 0, 0);
    let total: u128 = group.clone().map(|j| i.loads[j].demand as u128).sum();
    let mut stack = vec![(group.start, state, (0u128, 0usize, 0usize), total)];
    while let Some((j, current, s, remaining)) = stack.pop() {
        if s.0 + remaining < score.0 || s.0 + remaining == score.0 && s.1 + group.end - j < score.1
        {
            continue;
        }
        if j == group.end {
            if s > score {
                best = current;
                score = s
            }
            continue;
        }
        let load = &i.loads[j];
        let rem = remaining - u128::from(load.demand);
        let mut trial = current.clone();
        stack.push((j + 1, current, s, rem));
        if trial.reserve(i, net, j).is_ok() {
            let next = (
                s.0 + u128::from(load.demand),
                s.1 + 1,
                s.2 + usize::from(prior.contains(&load.id)),
            );
            stack.push((j + 1, trial, next, rem));
        }
    }
    best
}
