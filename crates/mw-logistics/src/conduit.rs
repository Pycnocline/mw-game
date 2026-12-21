//! Block names for conduits. Every tier is its own block with its own look,
//! so the name tells both the family and the tier.

use mw_world::{BlockId, BlockRegistry};
use std::collections::BTreeMap;

/// Highest tier suffix. Matches the material and grid tier range.
pub const MAX_TIER: u8 = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Family {
    ItemPipe,
    FluidPipe,
    Cable,
}

impl Family {
    pub const ALL: [Family; 3] = [Family::ItemPipe, Family::FluidPipe, Family::Cable];

    fn stem(self) -> &'static str {
        match self {
            Family::ItemPipe => "base:pipe",
            Family::FluidPipe => "base:fluid_pipe",
            Family::Cable => "base:cable",
        }
    }
}

/// `base:pipe_t3` for `(ItemPipe, 3)`.
pub fn block_name(family: Family, tier: u8) -> String {
    format!("{}_t{}", family.stem(), tier)
}

/// Reads a block name. The old unsuffixed names mean tier 0.
pub fn parse(name: &str) -> Option<(Family, u8)> {
    Family::ALL.into_iter().find_map(|f| {
        let rest = name.strip_prefix(f.stem())?;
        if rest.is_empty() {
            return Some((f, 0));
        }
        let tier: u8 = rest.strip_prefix("_t")?.parse().ok()?;
        (tier <= MAX_TIER && rest == format!("_t{tier}")).then_some((f, tier))
    })
}

/// Build variant of an item pipe block. All variants link and route like the
/// open pipe of the same tier; they differ in packet size and break behaviour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Variant {
    /// `base:pipe_tN`: standard width, cargo scatters when broken.
    Open,
    /// `base:pipe_sealed_tN`: standard width, cargo stays in the piece.
    Sealed,
    /// `base:pipe_wide_tN`: wide packet, cargo scatters when broken.
    Wide,
    /// `base:pipe_wide_sealed_tN`: wide packet, cargo stays in the piece.
    WideSealed,
}

impl Variant {
    /// The item pipe variants that have their own block names.
    pub const EXTRA: [Variant; 3] = [Variant::Sealed, Variant::Wide, Variant::WideSealed];

    /// Wide pipes carry the wide packet.
    pub fn is_wide(self) -> bool {
        matches!(self, Variant::Wide | Variant::WideSealed)
    }

    /// Sealed pipes keep their cargo when taken down.
    pub fn is_sealed(self) -> bool {
        matches!(self, Variant::Sealed | Variant::WideSealed)
    }

    fn stem(self) -> &'static str {
        match self {
            Variant::Open => "base:pipe",
            Variant::Sealed => "base:pipe_sealed",
            Variant::Wide => "base:pipe_wide",
            Variant::WideSealed => "base:pipe_wide_sealed",
        }
    }
}

/// `base:pipe_wide_sealed_t3` for `(WideSealed, 3)`.
pub fn variant_name(variant: Variant, tier: u8) -> String {
    format!("{}_t{}", variant.stem(), tier)
}

/// Single-block item pipe parts with a job of their own. They link and route
/// like the open tier 0 pipe; the job is applied by the world wiring.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Special {
    /// `base:pipe_filter`: only whitelisted items (at most nine) pass.
    Filter,
    /// `base:pipe_limiter`: the container behind keeps at most a set count of each item.
    Limiter,
    /// `base:pipe_extractor`: pulls from the container it touches, driven by a power part.
    Extractor,
    /// `base:pipe_check`: one-way pipe. It only carries cargo along the flow arrow set on its
    /// own cell; without an arrow the run through it stays closed.
    Check,
}

impl Special {
    /// Every special part.
    pub const ALL: [Special; 4] = [
        Special::Filter,
        Special::Limiter,
        Special::Extractor,
        Special::Check,
    ];

    /// The block name.
    pub fn block(self) -> &'static str {
        match self {
            Special::Filter => "base:pipe_filter",
            Special::Limiter => "base:pipe_limiter",
            Special::Extractor => "base:pipe_extractor",
            Special::Check => "base:pipe_check",
        }
    }
}

/// Single-tier junction pieces. They link like a tier 0 item pipe; a cell that touches three or
/// more pipe cells forks, and a sorter's exits can carry whitelists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum JunctionKind {
    /// `base:pipe_fork`: exits take turns.
    Fork,
    /// `base:pipe_sorter`: each exit has its own whitelist.
    Sorter,
}

impl JunctionKind {
    /// Both kinds, in registration order.
    pub const ALL: [JunctionKind; 2] = [JunctionKind::Fork, JunctionKind::Sorter];

    /// Block name, `base:pipe_fork` or `base:pipe_sorter`.
    pub fn block_name(self) -> &'static str {
        match self {
            JunctionKind::Fork => "base:pipe_fork",
            JunctionKind::Sorter => "base:pipe_sorter",
        }
    }
}

/// Parts that sit beside pipes: extractor drives and the transfer node. They are not pipes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    /// `base:hand_crank`: one pulse per right click.
    HandCrank,
    /// `base:clockwork_box`: wound by hand, one pulse per second until the turns run out.
    ClockworkBox,
    /// `base:small_driver`: one pulse per second on grid power.
    SmallDriver,
    /// `base:transfer_node`: sits on a chest and hands out packets to the pipe network around it.
    TransferNode,
    /// `base:route_node`: sits on a container and takes part in a routed network.
    RouteNode,
    /// `base:route_desk_block`: a route node that is always a desk and lists what the network can supply.
    RouteDesk,
}

impl Part {
    /// Every drive part.
    pub const ALL: [Part; 6] = [
        Part::HandCrank,
        Part::ClockworkBox,
        Part::SmallDriver,
        Part::TransferNode,
        Part::RouteNode,
        Part::RouteDesk,
    ];

    /// Whether the part is a node of a routed network.
    pub fn is_route(self) -> bool {
        matches!(self, Part::RouteNode | Part::RouteDesk)
    }

    /// The block name.
    pub fn block(self) -> &'static str {
        match self {
            Part::HandCrank => "base:hand_crank",
            Part::ClockworkBox => "base:clockwork_box",
            Part::SmallDriver => "base:small_driver",
            Part::TransferNode => "base:transfer_node",
            Part::RouteNode => "base:route_node",
            Part::RouteDesk => "base:route_desk_block",
        }
    }
}

/// Which registered blocks are conduits, and what each one is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConduitBlocks {
    by_id: BTreeMap<BlockId, (Family, u8)>,
    variants: BTreeMap<BlockId, Variant>,
    specials: BTreeMap<BlockId, Special>,
    parts: BTreeMap<BlockId, Part>,
    junctions: BTreeMap<BlockId, JunctionKind>,
}

impl ConduitBlocks {
    /// Looks up every legal name, so only blocks the pack really defines appear.
    pub fn from_registry(reg: &dyn BlockRegistry) -> Self {
        let mut by_id = BTreeMap::new();
        for f in Family::ALL {
            for tier in 0..=MAX_TIER {
                if let Some(id) = reg.lookup(&block_name(f, tier)) {
                    by_id.insert(id, (f, tier));
                }
            }
            if let Some(id) = reg.lookup(f.stem()) {
                by_id.entry(id).or_insert((f, 0));
            }
        }
        let mut variants = BTreeMap::new();
        for v in Variant::EXTRA {
            for tier in 0..=MAX_TIER {
                if let Some(id) = reg.lookup(&variant_name(v, tier)) {
                    by_id.insert(id, (Family::ItemPipe, tier));
                    variants.insert(id, v);
                }
            }
        }
        let mut specials = BTreeMap::new();
        for sp in Special::ALL {
            if let Some(id) = reg.lookup(sp.block()) {
                by_id.insert(id, (Family::ItemPipe, 0));
                specials.insert(id, sp);
            }
        }
        let mut junctions = BTreeMap::new();
        for k in JunctionKind::ALL {
            if let Some(id) = reg.lookup(k.block_name()) {
                by_id.insert(id, (Family::ItemPipe, 0));
                junctions.insert(id, k);
            }
        }
        let mut parts = BTreeMap::new();
        for p in Part::ALL {
            if let Some(id) = reg.lookup(p.block()) {
                parts.insert(id, p);
            }
        }
        Self {
            by_id,
            variants,
            specials,
            parts,
            junctions,
        }
    }

    /// Whether this block is a fork or sorter piece.
    pub fn junction(&self, id: BlockId) -> Option<JunctionKind> {
        self.junctions.get(&id).copied()
    }

    /// Build variant of an item pipe block; plain pipes are [`Variant::Open`].
    pub fn variant(&self, id: BlockId) -> Variant {
        self.variants.get(&id).copied().unwrap_or(Variant::Open)
    }

    /// The special part a block is, if any.
    pub fn special(&self, id: BlockId) -> Option<Special> {
        self.specials.get(&id).copied()
    }

    /// The drive part a block is, if any. Parts are not conduits.
    pub fn part(&self, id: BlockId) -> Option<Part> {
        self.parts.get(&id).copied()
    }

    pub fn get(&self, id: BlockId) -> Option<(Family, u8)> {
        self.by_id.get(&id).copied()
    }

    /// Block ids of one family, for `WorldTopology::conduits`.
    pub fn ids(&self, family: Family) -> Vec<BlockId> {
        self.by_id
            .iter()
            .filter(|(_, v)| v.0 == family)
            .map(|(&k, _)| k)
            .collect()
    }
}
