pub fn geothermal_slots_free(existing: u32) -> u32 {
    4u32.saturating_sub(existing)
}
