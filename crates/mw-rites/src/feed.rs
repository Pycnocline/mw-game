use crate::millis;
pub const PIPE_RATE: u32 = 10;
pub const JAR_RATE: u32 = 5;
pub const JAR_RANGE: i32 = 4;
pub const JAR_CAP: u32 = 64;
pub const REINFORCED_JAR_CAP: u32 = 4 * JAR_CAP;

#[derive(Default, Debug, Clone)]
pub struct Source {
    pub rate_per_s: u32,
    pub outages: Vec<(u64, u64)>,
}
impl Source {
    pub fn jar(distance: i32) -> Option<Self> {
        (0..=JAR_RANGE).contains(&distance).then(|| Self {
            rate_per_s: JAR_RATE,
            outages: Vec::new(),
        })
    }
    fn finish(&self, mut at: u64, amount: u32) -> u64 {
        let mut left = millis(amount, self.rate_per_s.min(PIPE_RATE));
        let mut windows = self.outages.clone();
        windows.sort_unstable();
        for (from, to) in windows {
            if from >= to || to <= at {
                continue;
            }
            let gap = from.saturating_sub(at);
            if left <= gap {
                return at.saturating_add(left);
            }
            left -= gap;
            at = to;
        }
        at.saturating_add(left)
    }
}

pub struct FeedPlan {
    pub steps: Vec<(usize, u32)>,
    pub craft_ms: u64,
}
/// An invalid component or permanently disconnected source cannot finish.
pub fn feed_finish_ms(plan: &FeedPlan, sources: &[Source; 10]) -> u64 {
    let mut at = 0;
    for &(kind, n) in &plan.steps {
        let Some(source) = sources.get(kind) else {
            return u64::MAX;
        };
        at = source.finish(at, n);
    }
    at.saturating_add(plan.craft_ms)
}
