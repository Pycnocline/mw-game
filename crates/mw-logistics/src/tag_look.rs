//! Player-facing look of a tag: a typed name, an icon index and a colour
//! index. Stored per world next to the [`TagMap`](crate::tag::TagMap).
//!
//! The icon and colour numbers only index tables the resource pack owns, so
//! this module never decides how many exist. A tag with no entry, or with
//! some fields unset, takes the pack's default look for that tag number.

use std::collections::BTreeMap;

use crate::tag::Tag;

/// Longest tag name, counted in characters.
pub const NAME_MAX: usize = 24;

/// What the player chose for one tag. `None` means "use the pack default".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TagLook {
    /// Typed name, at most [`NAME_MAX`] characters; empty means unnamed.
    pub name: String,
    /// Icon index into the pack's icon list.
    pub icon: Option<u16>,
    /// Colour index into the pack's colour list.
    pub color: Option<u8>,
}

/// Why a look was refused. The stored value is left unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookError {
    /// Tag 0 is the untagged group and has no plate.
    Untagged,
    /// The name is longer than [`NAME_MAX`] characters.
    NameTooLong,
}

/// Per-world table of tag looks, ordered by tag number so saves are stable.
#[derive(Clone, Debug, Default)]
pub struct TagLooks {
    map: BTreeMap<Tag, TagLook>,
}

impl TagLooks {
    /// Set the look of `tag`, replacing any earlier one.
    pub fn set(&mut self, tag: Tag, look: TagLook) -> Result<(), LookError> {
        if tag == 0 {
            return Err(LookError::Untagged);
        }
        if look.name.chars().count() > NAME_MAX {
            return Err(LookError::NameTooLong);
        }
        self.map.insert(tag, look);
        Ok(())
    }

    /// The stored look of `tag`, if the player set one.
    pub fn get(&self, tag: Tag) -> Option<&TagLook> {
        self.map.get(&tag)
    }

    /// Name of `tag`; empty when unnamed.
    pub fn name(&self, tag: Tag) -> &str {
        self.map.get(&tag).map_or("", |l| l.name.as_str())
    }

    /// Resolved `(icon, colour)` for the renderer: the player's choice where
    /// set, otherwise `default`, which the pack supplies for this tag number.
    /// `None` for tag 0: the untagged group draws no plate.
    pub fn look(&self, tag: Tag, default: (u16, u8)) -> Option<(u16, u8)> {
        if tag == 0 {
            return None;
        }
        let l = self.map.get(&tag);
        Some((
            l.and_then(|l| l.icon).unwrap_or(default.0),
            l.and_then(|l| l.color).unwrap_or(default.1),
        ))
    }

    /// All stored looks in tag order, for saving.
    pub fn entries(&self) -> impl Iterator<Item = (Tag, &TagLook)> + '_ {
        self.map.iter().map(|(t, l)| (*t, l))
    }
}
