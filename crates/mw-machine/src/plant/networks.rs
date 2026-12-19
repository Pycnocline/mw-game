//! Independent plants may share workers. A plant without proof of isolation
//! settles at its original position, after all earlier work has joined.

use super::{ParallelStats, Plant};
use mw_power::PageExecutor;
use std::cmp::Reverse;

impl Plant {
    /// Settle multiple production networks to the same game time. Results are
    /// in input order. A zero page size or a backwards target rejects the entire
    /// request before mutation. Other errors belong to the individual network
    /// and do not roll back or suppress settlement of unrelated networks.
    ///
    /// The caller's executor must support nested page visits within the same
    /// worker budget. Network isolation is proven from the registered machines
    /// or a still-valid window. External clients, handles and unproven policies
    /// retain input order, including any effects on later networks.
    pub fn advance_networks(
        plants: &mut [Plant],
        target_ms: u64,
        pool: &impl PageExecutor,
        page_size: usize,
    ) -> Vec<Result<ParallelStats, &'static str>> {
        let mut results = vec![Err("invalid target or page size"); plants.len()];
        if page_size == 0 || plants.iter().any(|p| p.now > target_ms) {
            return results;
        }

        let mut start = 0;
        while start < plants.len() {
            let end = start
                + plants[start..]
                    .iter()
                    .take_while(|p| p.can_share_workers())
                    .count();
            if end == start + 1 {
                results[start] = plants[start].advance_parallel(target_ms, pool, page_size);
            } else if end > start {
                let mut tasks: Vec<_> = plants[start..end]
                    .iter_mut()
                    .zip(&mut results[start..end])
                    .collect();
                // Start larger networks early. Equal-size ties retain input order
                // and each task owns its original result slot.
                tasks.sort_by_key(|(plant, _)| Reverse(plant.machines.len()));
                pool.for_each(&mut tasks, 1, |_, page| {
                    let (plant, result) = &mut page[0];
                    **result = plant.advance_parallel(target_ms, pool, page_size);
                });
            }
            if end == plants.len() {
                break;
            }
            // A shared tank, gate or callback may affect the very next plant.
            // Re-evaluate the following run only after settling this one.
            results[end] = plants[end].advance_parallel(target_ms, pool, page_size);
            start = end + 1;
        }
        results
    }

    fn can_share_workers(&self) -> bool {
        self.clients.is_empty()
            && self.parallel.isolated()
            && self.allocator.supports_independent_networks()
    }
}
