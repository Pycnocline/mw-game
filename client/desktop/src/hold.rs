//! Hold-to-mine and hold-to-place. A press acts at once, holding repeats, and
//! mining shows its progress. The world only decides when an edit is due.

use mw_scene::world::{Cell, Mining, MiningEvent, RepeatTimer, World};

#[derive(Default)]
pub struct Hold {
    mining: Mining,
    place: RepeatTimer,
    attack: bool,
    using: bool,
    pressed: bool,
    pub crack: Option<(Cell, f32)>,
}

impl Hold {
    pub fn button(&mut self, attack: bool, down: bool) {
        if attack {
            self.attack = down;
        } else {
            self.pressed |= down;
            self.using = down;
        }
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Advance by one frame. Returns the edits now due, `true` for removing.
    pub fn update(&mut self, world: &World, dt: f32) -> Vec<bool> {
        let mut due = Vec::new();
        let event = world.mine(&mut self.mining, self.attack, dt);
        if matches!(event, MiningEvent::Break(_)) {
            due.push(true);
        }
        self.crack = self
            .mining
            .current()
            .map(|(c, f)| (c.to_array(), f))
            .filter(|_| self.attack);
        let delay = world.place_delay();
        if self.place.tick(self.pressed, self.using, delay, dt) {
            due.push(false);
        }
        self.pressed = false;
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    fn aimed_down() -> World {
        let mut w = World::new(false);
        w.eye = Vec3::new(1.48, 1.62, 6.5);
        w.pitch = -std::f32::consts::FRAC_PI_2;
        w
    }

    #[test]
    fn holding_mines_with_progress_and_release_starts_over() {
        let w = aimed_down();
        assert_eq!(w.target(), Some([1, -1, 6]));
        let mut hold = Hold::default();
        assert!(hold.update(&w, 0.1).is_empty() && hold.crack.is_none());
        hold.button(true, true);
        assert!(hold.update(&w, 0.1).is_empty());
        let (cell, fraction) = hold.crack.expect("progress is shown");
        assert_eq!(cell, [1, -1, 6]);
        assert!((fraction - 1.0 / 3.0).abs() < 1e-3);
        hold.button(true, false);
        assert!(hold.update(&w, 0.1).is_empty() && hold.crack.is_none());
        hold.button(true, true);
        assert!(hold.update(&w, 0.2).is_empty());
        assert_eq!(hold.update(&w, 0.2), [true], "grass takes 0.3 s of holding");
        assert!(hold.crack.is_none());
    }

    #[test]
    fn the_lowest_floor_is_never_mined() {
        let mut w = aimed_down();
        for y in -3..=-1 {
            w.blocks.remove(&[1, y, 6]);
        }
        let mut hold = Hold::default();
        hold.button(true, true);
        for _ in 0..40 {
            assert!(hold.update(&w, 0.1).is_empty());
        }
        assert!(hold.crack.is_none());
    }

    #[test]
    fn pressing_places_at_once_and_holding_repeats() {
        let w = aimed_down();
        let mut hold = Hold::default();
        hold.button(false, true);
        assert_eq!(hold.update(&w, 0.01), [false]);
        assert!(hold.update(&w, 0.1).is_empty());
        assert_eq!(hold.update(&w, 0.1), [false]);
        hold.button(false, false);
        assert!(hold.update(&w, 0.5).is_empty());
    }
}
