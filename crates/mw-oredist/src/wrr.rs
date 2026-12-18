pub(crate) struct Weighted {
    weights: Vec<u32>,
    scores: Vec<i128>,
    total: i128,
}

impl Weighted {
    pub(crate) fn new(weights: Vec<u32>) -> Self {
        let total = weights.iter().map(|&w| i128::from(w)).sum();
        Self {
            scores: vec![0; weights.len()],
            weights,
            total,
        }
    }

    pub(crate) fn next(&mut self) -> Option<usize> {
        if self.total == 0 {
            return None;
        }
        let mut best = 0;
        for (i, &w) in self.weights.iter().enumerate() {
            self.scores[i] += i128::from(w);
            if self.scores[i] > self.scores[best] {
                best = i;
            }
        }
        self.scores[best] -= self.total;
        Some(best)
    }
}

/// 平滑加权轮询，累计相同时取表中靠前者。空表或全零没有产出。
pub fn wrr_sequence(weights: &[u32], n: usize) -> Vec<usize> {
    let mut w = Weighted::new(weights.to_vec());
    std::iter::from_fn(|| w.next()).take(n).collect()
}
