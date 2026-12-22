use crate::flow::{push, Network, State};
use crate::Hint;
use std::cmp::Reverse;

// A feasible unit transfer from A to B exists exactly when B can reach A
// in the residual network. A transfer across a gap >= 2 reduces the sum of
// squares. If none exists then any other feasible assignment decomposes
// into paths whose endpoint gaps are <= 1, so it cannot have a smaller
// descending output vector. Resolve equal-cost unit swaps by the prior draw,
// then by the stable supply index. Transfers never cross priority classes.
pub(crate) fn level(net: &Network, state: &mut State, hint: &Hint) {
    let rank = |k: usize| {
        let index = net.supplies[k].index;
        (
            Reverse(hint.source_out.get(index).copied().unwrap_or(0)),
            index,
        )
    };
    let mut start = 0;
    while start < net.supplies.len() {
        let mut end = start + 1;
        while end < net.supplies.len() && net.supplies[end].priority == net.supplies[start].priority
        {
            end += 1
        }
        let mut order: Vec<_> = (start..end).collect();
        'balance: loop {
            order.sort_unstable_by_key(|&k| (state.out[k], rank(k)));
            for &a in order.iter().rev() {
                for &b in &order {
                    if state.out[b] >= state.out[a] {
                        break;
                    }
                    let gap = state.out[a] - state.out[b];
                    let target = (gap + u64::from(rank(b) < rank(a))) / 2;
                    // 同一储能两口之间挪动不改整台用量。
                    let pool = |k: usize| net.supplies[k].pool.map(|p| p.0);
                    let spare = if pool(a).is_some() && pool(a) == pool(b) {
                        net.supplies[b].cap - state.out[b]
                    } else {
                        net.spare(&state.out, b)
                    };
                    let limit = target.min(spare);
                    if limit == 0 {
                        continue;
                    }
                    let sent = push(
                        net,
                        &mut state.flow,
                        net.supplies[b].node,
                        net.supplies[a].node,
                        limit,
                        false,
                    );
                    if sent > 0 {
                        state.out[a] -= sent;
                        state.out[b] += sent;
                        continue 'balance;
                    }
                }
            }
            break;
        }
        start = end;
    }
}

// Hint includes previous grants as ids rather than wattages. The symmetric
// difference is exact for binary grants. One changed demand can add one
// extra switch only if it was and still is granted. On a tie, guard against
// this extra switch if the fresh allocation would have dropped that id.
pub(crate) fn more_switches(
    hint: &Hint,
    hinted: &mw_power::Allocation,
    fresh: &mw_power::Allocation,
) -> bool {
    let prior: std::collections::BTreeSet<_> = hint.granted.iter().copied().collect();
    let cost = |a: &mw_power::Allocation| {
        let flips = a
            .loads
            .iter()
            .filter(|r| prior.contains(&r.id) != (r.granted > 0))
            .count();
        let draw: u128 = a
            .source_out
            .iter()
            .zip(&hint.source_out)
            .map(|(x, y)| u128::from(x.abs_diff(*y)))
            .sum();
        flips as u128 + draw
    };
    let (h, f) = (cost(hinted), cost(fresh));
    h > f
        || h == f
            && hinted
                .loads
                .iter()
                .zip(&fresh.loads)
                .any(|(a, b)| a.granted > 0 && b.granted == 0 && prior.contains(&a.id))
}
