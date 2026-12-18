use crate::Cu;
pub fn water_output_cu(per_cell_cu: Cu, flowing: u32) -> Cu {
    per_cell_cu.saturating_mul(u64::from(flowing.min(9)))
}
