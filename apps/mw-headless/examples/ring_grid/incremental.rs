//! 只有此处依赖局部接线接口，完整重建走原有的 Grid::set_network。
use mw_machine::{ParallelStats, Plant};
use mw_power::Link;

pub(crate) fn edit(plant: &mut Plant, index: usize, cable: Link, remove: bool) {
    if remove {
        assert_eq!(plant.remove_cable(index).unwrap(), cable);
    } else {
        plant.insert_cable(index, cable).unwrap();
    }
}

pub(crate) fn verify(stats: ParallelStats, rebuild: bool) {
    assert_eq!(stats.fallback_solves, 0);
    assert_eq!(
        stats.star_solves + stats.radial_solves + stats.mesh_solves,
        u64::from(rebuild),
        "初次建局与全量重建各配电一次，局部拆接沿用生产窗口"
    );
}
