use mw_power::{AllocInput, Allocation, Power, TermStatus};

/// Adjacent equal class numbers form a peer group. Smaller numbers go first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoadClass(pub Vec<u32>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupplySharing {
    IndexFirst,
    Level,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hint {
    /// Previous load ids, not positions in the current input.
    pub granted: Vec<usize>,
    /// Previous source outputs, or empty when unknown.
    pub source_out: Vec<Power>,
}

#[derive(Clone, Debug)]
pub struct Options {
    pub classes: Option<LoadClass>,
    pub sharing: SupplySharing,
    /// Larger groups use stable maximal admission instead of subset search.
    pub exact_limit: usize,
    pub hint: Hint,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            classes: None,
            sharing: SupplySharing::IndexFirst,
            exact_limit: 12,
            hint: Hint::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Detailed {
    pub allocation: Allocation,
    /// Positive in the link.a to link.b direction.
    pub link_flow: Vec<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OptError {
    ClassOrder,
    HintLength,
    BadIndex,
}

pub(crate) fn validate(i: &AllocInput, opts: &Options) -> Result<(), OptError> {
    let (s, t) = (i.spec, i.topo);
    if let Some(LoadClass(c)) = &opts.classes {
        if c.len() != i.loads.len() || c.windows(2).any(|w| w[0] > w[1]) {
            return Err(OptError::ClassOrder);
        }
    }
    if !opts.hint.source_out.is_empty() && opts.hint.source_out.len() != s.sources.len() {
        return Err(OptError::HintLength);
    }
    if i.source_avail.len() != s.sources.len()
        || t.source_status.len() != s.sources.len()
        || i.store_avail.len() != s.stores.len()
        || i.store_room.len() != s.stores.len()
        || t.store_status.len() != s.stores.len()
        || t.segment_of.len() != s.nodes
        || t.segment_of.iter().any(|&v| v >= t.segment_tier.len())
        || s.links.iter().any(|l| l.a >= s.nodes || l.b >= s.nodes)
        || s.sources
            .iter()
            .zip(&t.source_status)
            .any(|(v, &status)| v.port.node >= s.nodes && status != TermStatus::NoSupply)
        || s.stores
            .iter()
            .zip(&t.store_status)
            .any(|(v, &status)| v.port.node >= s.nodes && status != TermStatus::NoSupply)
    {
        return Err(OptError::BadIndex);
    }
    Ok(())
}
