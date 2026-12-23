//! 人走开后工地照常施工：挑出要留在内存里的区块。单机和服务端共用。

use std::collections::HashSet;
use std::hash::Hash;

/// 一处工地最多留住的区块数。超出的部分等前面的做完再轮到。
pub const MAX_HELD: usize = 96;
/// 工程仓周围取料的范围，格：附近的箱子和库网终端都在里面。
const DEPOT_SPAN: i32 = 8;

/// 工程仓周围要保住的取样格。
pub fn depot_cells([x, y, z]: [i32; 3]) -> impl Iterator<Item = [i32; 3]> {
    const STEPS: [i32; 3] = [-DEPOT_SPAN, 0, DEPOT_SPAN];
    STEPS.into_iter().flat_map(move |dx| {
        STEPS
            .into_iter()
            .flat_map(move |dy| STEPS.into_iter().map(move |dz| [x + dx, y + dy, z + dz]))
    })
}

/// 从工程仓周围的区块 `near`、还有活的区块 `sites` 和上次留下的 `kept` 里挑出这次要留的。
/// 没有活就一个也不留。先工程仓周围，再保住上次已经留下且还有活的，最后按任务顺序补满，
/// 免得任务轮换时区块反复装卸。
pub fn pick_held<C: Copy + Eq + Hash>(near: &[C], sites: &[C], kept: &HashSet<C>) -> HashSet<C> {
    let mut held = HashSet::new();
    if sites.is_empty() {
        return held;
    }
    let wanted: HashSet<C> = sites.iter().copied().collect();
    let again = kept.iter().filter(|c| wanted.contains(c));
    for &chunk in near.iter().chain(again).chain(sites) {
        if held.len() >= MAX_HELD {
            break;
        }
        held.insert(chunk);
    }
    held
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_depot_comes_first_and_nothing_is_held_without_work() {
        let kept = HashSet::new();
        assert!(pick_held(&[1], &[], &kept).is_empty());
        let sites: Vec<i32> = (10..500).collect();
        let held = pick_held(&[1], &sites, &HashSet::from([400]));
        assert_eq!(held.len(), MAX_HELD);
        assert!(held.contains(&1) && held.contains(&400) && !held.contains(&499));
        assert_eq!(depot_cells([0, 0, 0]).count(), 27);
    }
}
