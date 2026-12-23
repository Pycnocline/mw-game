//! Integer grid dispatch with optional peer groups and level sharing.
//! A solve owns all reservations. No grid or previous dispatch is mutated.
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

mod accept;
mod charge;
mod check;
mod cost;
mod feasible;
mod flow;
mod options;
mod split;

pub use check::{check_allocation, Violation};
pub use options::*;

use flow::Network;
use mw_power::{AllocInput, Allocation, Allocator, LoadResult, TermStatus, Wait};

#[derive(Clone, Debug, Default)]
pub struct OptAllocator {
    pub opts: Options,
}

impl OptAllocator {
    pub fn new(opts: Options) -> Self {
        Self { opts }
    }

    pub fn solve(&self, input: &AllocInput) -> Result<Detailed, OptError> {
        validate(input, &self.opts)?;
        let net = Network::new(input);
        let mut allocation = reservations(input, &net, &self.opts);
        let hint = &self.opts.hint;
        if !hint.source_out.is_empty()
            || (input.spec.sources.is_empty() && !hint.granted.is_empty())
        {
            let fresh = Options {
                hint: Hint::default(),
                ..self.opts.clone()
            };
            let reference = reservations(input, &net, &fresh);
            if split::more_switches(hint, &allocation, &reference) {
                allocation = reference;
            }
        }
        let link_flow = cost::route(input, &net, &allocation)?;
        allocation.link_used = link_flow.iter().map(|f| f.unsigned_abs()).collect();
        Ok(Detailed {
            allocation,
            link_flow,
        })
    }
}

fn reservations(input: &AllocInput, net: &Network, opts: &Options) -> Allocation {
    let mut state = accept::select(input, net, opts);
    if opts.sharing == SupplySharing::Level {
        split::level(net, &mut state, &opts.hint);
    }
    // Reserve charging against the already approved paths. Reoptimizing
    // the signed meter readings must never change a terminal reservation.
    state.charge(input, net)
}

impl Allocator for OptAllocator {
    fn allocate(&self, input: &AllocInput) -> Allocation {
        self.solve(input)
            .or_else(|_| Self::default().solve(input))
            .map(|d| d.allocation)
            .unwrap_or_else(|_| unavailable(input))
    }
}

// Even a structurally invalid public AllocInput must not panic or produce a
// short output vector that would break Grid::advance.
fn unavailable(input: &AllocInput) -> Allocation {
    Allocation {
        loads: input
            .loads
            .iter()
            .map(|l| LoadResult {
                id: l.id,
                granted: 0,
                wait: Wait::Status(TermStatus::NoSupply),
            })
            .collect(),
        source_out: vec![0; input.spec.sources.len()],
        store_in: vec![0; input.spec.stores.len()],
        store_out: vec![0; input.spec.stores.len()],
        link_used: vec![0; input.spec.links.len()],
    }
}
