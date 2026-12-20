//! Order terminal preview: what a customer sees before placing an order.
//! Plain arithmetic over figures the caller reads from the machine; the line's
//! blocker comes from [`super::line::Line::blocker`].

/// Figures of one batch of the chosen recipe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BatchFigures {
    /// Items one batch delivers; above 0.
    pub items: u64,
    /// Game milliseconds one batch takes.
    pub ms: u64,
    /// Peak power of the machine while running.
    pub peak_power: u64,
    /// Energy one batch uses.
    pub energy: u64,
}

/// What the terminal shows for an order of `qty` items on one machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preview {
    /// Batches needed.
    pub batches: u64,
    /// Game milliseconds until the first batch is out.
    pub first_batch_ms: u64,
    /// Game milliseconds until the whole order is out.
    pub total_ms: u64,
    /// Peak power.
    pub peak_power: u64,
    /// Total energy.
    pub energy: u64,
}

/// Previews an order; `None` for a batch of 0 items. Batches run one after
/// another on the single machine.
pub fn preview(qty: u64, b: BatchFigures) -> Option<Preview> {
    if b.items == 0 {
        return None;
    }
    let batches = qty.div_ceil(b.items);
    Some(Preview {
        batches,
        first_batch_ms: b.ms,
        total_ms: batches * b.ms,
        peak_power: b.peak_power,
        energy: batches * b.energy,
    })
}
