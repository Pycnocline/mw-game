//! 分配电力、推进在制批次并出货。

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use crate::group::{Cohort, Group, GroupId};
use crate::ledger::{add, take, Ledger, Res};

/// 电力按开工先后分配（同刻按组身份，再按进度多者优先），分不到的批次暂停一刻。
/// `consumed` 里的产物厂内自用，直接进库存。有电的批次推进 `pace_ms` 毫秒。
pub(crate) fn progress(
    groups: &mut BTreeMap<GroupId, Group>,
    ledger: &mut Ledger,
    consumed: &BTreeSet<Res>,
    mut power: u64,
    pace_ms: u64,
) {
    let mut queue = Vec::new();
    for (id, group) in groups.iter() {
        let cohorts = group.running.iter().enumerate();
        queue.extend(cohorts.map(|(i, c)| (c.started, id, Reverse(c.progress_ms), i)));
    }
    queue.sort();
    let mut powered = BTreeMap::<(GroupId, usize), u64>::new();
    for (_, id, _, i) in queue {
        let group = &groups[id];
        let count = group.running[i].count;
        let n = power
            .checked_div(group.mode.power)
            .map_or(count, |fit| count.min(fit));
        power -= n * group.mode.power;
        powered.insert((id.clone(), i), n);
    }
    for (id, group) in groups.iter_mut() {
        let duration = group.mode.duration_ms;
        let before = std::mem::take(&mut group.running);
        for (i, cohort) in before.into_iter().enumerate() {
            let on = powered.get(&(id.clone(), i)).copied().unwrap_or(0);
            let idle = cohort.count - on;
            if idle > 0 {
                let count = idle;
                push(
                    &mut group.running,
                    Cohort {
                        count,
                        ..cohort.clone()
                    },
                );
            }
            if on == 0 {
                continue;
            }
            let progress_ms = cohort.progress_ms + pace_ms;
            if progress_ms < duration {
                let moved = Cohort {
                    progress_ms,
                    count: on,
                    ..cohort
                };
                push(&mut group.running, moved);
                continue;
            }
            for &(res, k) in &cohort.outputs {
                take(&mut ledger.reserved, res, k * on);
                let to = match consumed.contains(&res) {
                    true => &mut ledger.stock,
                    false => &mut ledger.ready,
                };
                add(to, res, k * on);
            }
        }
    }
}

/// 并入开工时刻、进度与产出都相同的合批。
pub(crate) fn push(running: &mut Vec<Cohort>, cohort: Cohort) {
    let same = running.iter_mut().find(|c| {
        c.started == cohort.started
            && c.progress_ms == cohort.progress_ms
            && c.outputs == cohort.outputs
    });
    match same {
        Some(found) => found.count += cohort.count,
        None => running.push(cohort),
    }
}
