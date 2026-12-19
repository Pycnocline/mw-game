//! The host lends its grid to a machine plant, then takes it back between
//! simulation calls. Only an unchanged round trip may restore prior grants.
use super::parallel::{Parallel, Window};
use super::Plant;
use std::sync::Arc;

#[derive(Default)]
pub(super) struct Exchange {
    // Travels with the grid. Revoked on mutable access or independent advance.
    attached: Option<Arc<()>>,
    // Stays with the machines. Revoked on any change to the production window.
    parked: Option<(Arc<()>, Window)>,
}

impl Parallel {
    fn park(&mut self) {
        if let Some(window) = self.window.take() {
            let key = Arc::new(());
            self.exchange.attached = Some(key.clone());
            self.exchange.parked = Some((key, window));
        }
    }

    fn resume(&mut self) {
        let state = &mut self.exchange;
        if let (Some(actual), Some((expected, window))) = (&state.attached, &state.parked) {
            if Arc::ptr_eq(actual, expected) {
                self.window = Some(*window);
                *state = Exchange::default();
            }
        }
    }
}

impl Plant {
    /// Bind a prepared list of (stable machine ID, grid node) pairs.
    ///
    /// Reusing the same immutable list skips per-terminal work. A weak reference
    /// prevents address reuse, without keeping a discarded layout alive. A
    /// topology change must still update the grid as usual.
    pub fn bind_machine_nodes(&mut self, nodes: &Arc<[(usize, usize)]>) {
        let identity = Arc::downgrade(nodes);
        let private = !self.parallel.exposed();
        if private
            && self
                .parallel
                .bound
                .as_ref()
                .is_some_and(|last| last.ptr_eq(&identity))
        {
            return;
        }
        for &(id, node) in nodes.iter() {
            self.set_machine_node(id, node);
        }
        self.parallel.bound = private.then_some(identity);
    }

    /// Exchange only the two power grids. Returning the identical unmodified
    /// grid to unchanged machines reactivates its production window. Any
    /// intervening mutable grid access, settlement or load change invalidates it.
    /// Neither the machine clocks nor the latest flow reports are exchanged.
    pub fn exchange_grid(&mut self, other: &mut Self) {
        self.parallel.park();
        other.parallel.park();
        std::mem::swap(&mut self.grid, &mut other.grid);
        std::mem::swap(
            &mut self.parallel.exchange.attached,
            &mut other.parallel.exchange.attached,
        );
        self.parallel.resume();
        other.parallel.resume();
    }
}
