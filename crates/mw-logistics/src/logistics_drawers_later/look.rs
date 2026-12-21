//! Gauge kit reading, label key and frame bench look.

/// What the gauge kit shows on the cabinet front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gauge {
    /// Red edge: every slot is full.
    pub red_edge: bool,
    /// Fill in thousandths; only from the second kit tier.
    pub fill_permille: Option<u32>,
}

/// Gauge reading for kit `tier` (0 or 1): tier 0 lights the red edge when
/// full, tier 1 also shows the fill ratio. `None` for an unknown tier.
pub fn gauge(tier: u8, used: u32, capacity: u32) -> Option<Gauge> {
    if tier > 1 {
        return None;
    }
    let full = capacity > 0 && used >= capacity;
    let permille =
        (capacity > 0).then(|| (u64::from(used.min(capacity)) * 1000 / u64::from(capacity)) as u32);
    Some(Gauge {
        red_edge: full,
        fill_permille: if tier == 1 { permille } else { None },
    })
}

/// Name and count display on a container front; the label key toggles it.
/// Access rules never depend on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Label {
    shown: bool,
}

impl Default for Label {
    fn default() -> Self {
        Self { shown: true }
    }
}

impl Label {
    /// Right click with the key: flips the display, returns the new state.
    pub fn toggle(&mut self) -> bool {
        self.shown = !self.shown;
        self.shown
    }

    /// The text to draw, or `None` while hidden.
    pub fn text<'a>(&self, name: &'a str, count: u32) -> Option<(&'a str, u32)> {
        self.shown.then_some((name, count))
    }
}

/// The three looks the frame bench sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Side faces.
    Side,
    /// Front face.
    Front,
    /// Edge trim.
    Edge,
}

/// Look of a cabinet, chest or barrel: a frame material per part.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    side: Option<u32>,
    front: Option<u32>,
    edge: Option<u32>,
}

impl Look {
    /// Sets one part to `material` (a frame material id). Look only.
    pub fn set(&mut self, part: Part, material: u32) {
        match part {
            Part::Side => self.side = Some(material),
            Part::Front => self.front = Some(material),
            Part::Edge => self.edge = Some(material),
        }
    }

    /// The material of `part`, `None` while it keeps the default.
    pub fn get(&self, part: Part) -> Option<u32> {
        match part {
            Part::Side => self.side,
            Part::Front => self.front,
            Part::Edge => self.edge,
        }
    }
}
