/// Check all outputs together before committing any inputs.
pub trait Space {
    fn short_by(&self, need: &[(&str, u32)]) -> Vec<(String, u32)>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capacity(pub u32);

impl Space for Capacity {
    fn short_by(&self, need: &[(&str, u32)]) -> Vec<(String, u32)> {
        let total = need
            .iter()
            .fold(0u64, |n, (_, count)| n.saturating_add(u64::from(*count)));
        let missing = total.saturating_sub(u64::from(self.0));
        if missing == 0 {
            Vec::new()
        } else {
            vec![("*".into(), u32::try_from(missing).unwrap_or(u32::MAX))]
        }
    }
}
