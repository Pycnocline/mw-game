//! Cosmetic parts: facade plate, colour band, status lamp. Looks only.

/// The look set on a conduit, cover or container. It never touches
/// connections, capacity or transport.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Skin {
    facade: Option<u32>,
    band: Option<u8>,
}

impl Skin {
    /// Makes the part look like the neighbouring block `block`.
    pub fn set_facade(&mut self, block: u32) {
        self.facade = Some(block);
    }

    /// Puts a colour band on, by palette index.
    pub fn set_band(&mut self, color: u8) {
        self.band = Some(color);
    }

    /// Takes the plate off.
    pub fn clear_facade(&mut self) {
        self.facade = None;
    }

    /// Block it imitates.
    pub fn facade(&self) -> Option<u32> {
        self.facade
    }

    /// Band colour index.
    pub fn band(&self) -> Option<u8> {
        self.band
    }
}

/// Status lamp: glow level 1 to 15 from a signal strength, `None` when off.
/// Which colour each level takes is the client's palette.
pub fn lamp_level(strength: u8) -> Option<u8> {
    (strength > 0).then_some(strength.min(15))
}
