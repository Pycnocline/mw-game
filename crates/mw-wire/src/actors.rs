//! Receiver-side actor replication state and kind table mapping.

use crate::WireError;
use mw_world::NameTable;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// Append-only `"actor"` kind name table update synced from server to client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActorKindTable {
    /// Expected number of entries already present on the receiver.
    pub base_len: u32,
    /// Kind names appended starting at `base_len`.
    pub names: Vec<String>,
}

/// One incremental actor lifecycle or pose delta sent on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireActorDelta {
    /// An actor entered the observer's active set.
    Spawned {
        /// Monotonic world-unique actor identifier.
        id: u64,
        /// Slot index in the synced remote `"actor"` kind table.
        kind_slot: u32,
        /// World position in millimeters `(x, y, z)`.
        pos_mm: [i32; 3],
        /// Linear velocity in millimeters per second `(x, y, z)`.
        vel_mm_s: [i32; 3],
        /// Facing yaw angle in millidegrees.
        yaw_mdeg: i32,
    },
    /// An active actor changed pose.
    Moved {
        /// Monotonic world-unique actor identifier.
        id: u64,
        /// World position in millimeters `(x, y, z)`.
        pos_mm: [i32; 3],
        /// Linear velocity in millimeters per second `(x, y, z)`.
        vel_mm_s: [i32; 3],
        /// Facing yaw angle in millidegrees.
        yaw_mdeg: i32,
    },
    /// An actor left the observer's active set.
    Removed {
        /// Monotonic world-unique actor identifier.
        id: u64,
    },
}

/// A revisioned batch of incremental actor deltas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActorDeltaBatch {
    /// Revision immediately preceding this batch.
    pub base_rev: u64,
    /// Revision reached after applying this batch (strictly greater than `base_rev`).
    pub new_rev: u64,
    /// Ordered deltas to apply atomically.
    pub deltas: Vec<WireActorDelta>,
}

/// Replicated actor state indexed by the receiver's local kind handle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplicatedActor {
    /// Monotonic world-unique actor identifier.
    pub id: u64,
    /// Stable kind name resolved from the synced remote table.
    pub kind_name: String,
    /// Local kind handle mapped from `kind_name` (never defaulted to slot 0).
    pub kind_handle: u32,
    /// World position in millimeters `(x, y, z)`.
    pub pos_mm: [i32; 3],
    /// Linear velocity in millimeters per second `(x, y, z)`.
    pub vel_mm_s: [i32; 3],
    /// Facing yaw angle in millidegrees.
    pub yaw_mdeg: i32,
}

/// Errors returned when validating or applying actor table updates and deltas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActorSyncError {
    /// Underlying wire decoding or table-gap error.
    Wire(WireError),
    /// Delta referenced a remote kind slot outside the synced table.
    UnknownKindSlot(u32),
    /// Synced remote kind name does not exist in the receiver's local registry.
    UnmappedKind(String),
    /// Attempted to spawn an actor identifier that is already present.
    DuplicateActor(u64),
    /// Attempted to move or remove an actor identifier that is not present.
    UnknownActor(u64),
    /// Delta batch base revision did not match the replicator's current revision.
    RevisionGap {
        /// Current revision stored on the receiver.
        have: u64,
        /// Base revision advertised by the incoming batch.
        base: u64,
    },
}

impl From<WireError> for ActorSyncError {
    fn from(err: WireError) -> Self {
        Self::Wire(err)
    }
}

impl fmt::Display for ActorSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wire(e) => write!(f, "actor wire error: {e:?}"),
            Self::UnknownKindSlot(slot) => write!(f, "unknown remote actor kind slot {slot}"),
            Self::UnmappedKind(name) => write!(f, "unmapped remote actor kind {name}"),
            Self::DuplicateActor(id) => write!(f, "duplicate replicated actor id {id}"),
            Self::UnknownActor(id) => write!(f, "unknown replicated actor id {id}"),
            Self::RevisionGap { have, base } => {
                write!(f, "actor revision gap: have {have}, batch base {base}")
            }
        }
    }
}

impl std::error::Error for ActorSyncError {}

/// Receiver-side state that maps remote kind slots to local handles and applies deltas.
#[derive(Debug, Clone, Default)]
pub struct ActorReplicator {
    remote_names: Vec<String>,
    remote_seen: BTreeSet<String>,
    local_handles: BTreeMap<String, u32>,
    to_local: Vec<Option<u32>>,
    actors: BTreeMap<u64, ReplicatedActor>,
    rev: u64,
}

impl ActorReplicator {
    /// Create a replicator using a local `"actor"` [`NameTable`] for slot resolution.
    pub fn new(local_table: &NameTable) -> Self {
        Self::from_local_names(local_table.names())
    }

    /// Create a replicator from local `"actor"` kind names ordered by local handle.
    pub fn from_local_names(names: &[String]) -> Self {
        let local_handles = names
            .iter()
            .enumerate()
            .map(|(i, name)| (name.clone(), i as u32))
            .collect();
        Self {
            local_handles,
            ..Self::default()
        }
    }

    /// Number of entries currently synced in the remote kind table.
    pub fn remote_table_len(&self) -> u32 {
        self.remote_names.len() as u32
    }

    /// Current applied delta revision.
    pub fn revision(&self) -> u64 {
        self.rev
    }

    /// Number of active replicated actors.
    pub fn len(&self) -> usize {
        self.actors.len()
    }

    /// Whether no replicated actors are currently active.
    pub fn is_empty(&self) -> bool {
        self.actors.is_empty()
    }

    /// Look up a replicated actor by identifier.
    pub fn get(&self, id: u64) -> Option<&ReplicatedActor> {
        self.actors.get(&id)
    }

    /// Iterate over all replicated actors ordered by identifier.
    pub fn iter(&self) -> impl Iterator<Item = &ReplicatedActor> {
        self.actors.values()
    }

    /// Apply an append-only remote `"actor"` kind table update.
    pub fn apply_table(&mut self, update: &ActorKindTable) -> Result<(), ActorSyncError> {
        let have = self.remote_table_len();
        if update.base_len != have {
            return Err(WireError::TableGap {
                have,
                base: update.base_len,
            }
            .into());
        }
        if update.names.len() > (u32::MAX - have) as usize {
            return Err(WireError::BadPalette.into());
        }
        let mut staged = BTreeSet::new();
        for name in &update.names {
            if name.is_empty() || self.remote_seen.contains(name) || !staged.insert(name) {
                return Err(WireError::BadPalette.into());
            }
        }
        for name in &update.names {
            self.remote_seen.insert(name.clone());
            self.remote_names.push(name.clone());
            self.to_local.push(self.local_handles.get(name).copied());
        }
        Ok(())
    }

    /// Resolve a remote kind slot to `(name, local_handle)`, rejecting unknown or unmapped slots.
    pub fn resolve_slot(&self, slot: u32) -> Result<(&str, u32), ActorSyncError> {
        let idx = slot as usize;
        let name = self
            .remote_names
            .get(idx)
            .ok_or(ActorSyncError::UnknownKindSlot(slot))?;
        let local = self
            .to_local
            .get(idx)
            .copied()
            .flatten()
            .ok_or_else(|| ActorSyncError::UnmappedKind(name.clone()))?;
        Ok((name.as_str(), local))
    }

    /// Apply a single incremental delta deterministically.
    pub fn apply_delta(&mut self, delta: &WireActorDelta) -> Result<(), ActorSyncError> {
        match *delta {
            WireActorDelta::Spawned {
                id,
                kind_slot,
                pos_mm,
                vel_mm_s,
                yaw_mdeg,
            } => {
                if self.actors.contains_key(&id) {
                    return Err(ActorSyncError::DuplicateActor(id));
                }
                let (name, kind_handle) = self.resolve_slot(kind_slot)?;
                self.actors.insert(
                    id,
                    ReplicatedActor {
                        id,
                        kind_name: name.to_owned(),
                        kind_handle,
                        pos_mm,
                        vel_mm_s,
                        yaw_mdeg,
                    },
                );
            }
            WireActorDelta::Moved {
                id,
                pos_mm,
                vel_mm_s,
                yaw_mdeg,
            } => {
                let actor = self
                    .actors
                    .get_mut(&id)
                    .ok_or(ActorSyncError::UnknownActor(id))?;
                actor.pos_mm = pos_mm;
                actor.vel_mm_s = vel_mm_s;
                actor.yaw_mdeg = yaw_mdeg;
            }
            WireActorDelta::Removed { id } => {
                self.actors
                    .remove(&id)
                    .ok_or(ActorSyncError::UnknownActor(id))?;
            }
        }
        Ok(())
    }

    /// Validate and atomically apply a revisioned batch of incremental actor deltas.
    pub fn apply_batch(&mut self, batch: &ActorDeltaBatch) -> Result<(), ActorSyncError> {
        if batch.base_rev != self.rev {
            return Err(ActorSyncError::RevisionGap {
                have: self.rev,
                base: batch.base_rev,
            });
        }
        if batch.new_rev <= batch.base_rev {
            return Err(WireError::BadRun.into());
        }
        let mut staged = self.clone();
        for delta in &batch.deltas {
            staged.apply_delta(delta)?;
        }
        staged.rev = batch.new_rev;
        *self = staged;
        Ok(())
    }
}
