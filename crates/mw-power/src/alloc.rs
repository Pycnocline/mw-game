//! Allocation layer: pure data in, pure data out. Swap [`Allocator`] to change the
//! algorithm; settlement and callers do not care how the answer was found.

use crate::route::Method;
use crate::topology::Topology;
use crate::types::*;

/// Why a load received nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    None,
    Status(TermStatus),
    /// The load's own port is smaller than its demand.
    PortLimit,
    /// Sources cannot deliver a whole batch.
    SourceShort,
    /// This link (cable or transformer, by index) is the saturated bottleneck.
    Link(usize),
    NoPath,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadResult {
    pub id: usize,
    pub granted: Power,
    pub wait: Wait,
}

pub struct AllocInput<'a> {
    pub spec: &'a GridSpec,
    pub topo: &'a Topology,
    /// Output each source could give now, before its own caps.
    pub source_avail: Vec<Power>,
    /// Discharge each store could give now.
    pub store_avail: Vec<Power>,
    /// Energy room, expressed as the power that fills it in one millisecond.
    pub store_room: Vec<Power>,
    /// In priority order: earlier loads are served first.
    pub loads: &'a [LoadReq],
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Allocation {
    pub loads: Vec<LoadResult>,
    pub source_out: Vec<Power>,
    pub store_out: Vec<Power>,
    pub store_in: Vec<Power>,
    pub link_used: Vec<Power>,
}

pub trait Allocator: Send + Sync {
    fn allocate(&self, input: &AllocInput) -> Allocation;

    /// Opt in only if all decisions are local to the supplied network and
    /// concurrent calls on independent networks cannot affect each other.
    fn supports_independent_networks(&self) -> bool {
        false
    }

    /// Allow priority-preserving star and radial allocations and reuse across
    /// unchanged intervals. Only opt in if both are equivalent to this strategy
    /// and calls to `allocate` have no side effects.
    fn supports_flow_windows(&self) -> bool {
        false
    }

    /// Allow exact component isolation and paged bus allocation. The default
    /// preserves external strategies, even when they allow star windows.
    fn supports_scheduled_flow(&self) -> bool {
        false
    }

    /// Also allow grouping multiple sources by stable priority on a path
    /// or cycle. Only valid for the same signed residual flow semantics.
    fn supports_multi_source_windows(&self) -> bool {
        false
    }

    /// Allow ordered multi-source routing on undirected trees. This requires
    /// signed residuals, whole batches and the same failure order as FlowAllocator.
    fn supports_ranked_trees(&self) -> bool {
        false
    }

    /// Opt in to summing unsigned shortest-path reservations when no
    /// request on a simple cable ring or path needs a detour.
    fn supports_greedy_line(&self) -> bool {
        false
    }

    /// Allow exact single-source shortest-path aggregation and reuse of the
    /// same grants when cutting or restoring a proven redundant cable.
    /// Star and radial equivalence alone does not imply mesh equivalence.
    fn supports_mesh_windows(&self) -> bool {
        false
    }
}

/// Loads in order, each by shortest path, whole batch or nothing.
pub struct GreedyAllocator;

/// Maximize grants in load priority order, taking whole batches only.
///
/// A supply is exhausted or has no residual path before the next one is
/// tried. Once cut off, it stays cut off for this load: augmenting paths
/// from other supplies cannot enter the set unable to reach that load.
/// Thus a failed batch has no feasible routing with earlier grants fixed.
/// Lower priority batches never displace a higher priority grant.
pub struct FlowAllocator;

impl Allocator for GreedyAllocator {
    fn supports_greedy_line(&self) -> bool {
        true
    }

    fn allocate(&self, input: &AllocInput) -> Allocation {
        crate::solve::allocate(input, Method::Greedy)
    }
}

impl Allocator for FlowAllocator {
    fn supports_independent_networks(&self) -> bool {
        true
    }

    fn allocate(&self, input: &AllocInput) -> Allocation {
        crate::solve::allocate(input, Method::Flow)
    }

    fn supports_flow_windows(&self) -> bool {
        true
    }

    fn supports_scheduled_flow(&self) -> bool {
        true
    }

    fn supports_multi_source_windows(&self) -> bool {
        true
    }

    fn supports_ranked_trees(&self) -> bool {
        true
    }

    fn supports_mesh_windows(&self) -> bool {
        true
    }
}
