use super::*;

impl Ring {
    /// Returns (grid debit, actual upkeep), both in milliunits.
    pub(super) fn power(&mut self, mut dt: u64, supply: u64) -> (u128, u128) {
        let spec = RINGS[self.gen];
        let supply = supply.min(spec.port_cap);
        let mut grid = 0;
        if self.state == RingState::Charging && supply > 0 {
            let charge_ms = (spec.start_mu - self.buffer).div_ceil(supply).min(dt);
            self.buffer += charge_ms * supply;
            grid += u128::from(charge_ms * supply);
            dt -= charge_ms;
            if self.buffer >= spec.start_mu {
                self.state = RingState::Running
            }
        }
        if dt == 0 || self.state == RingState::Charging {
            return (grid, 0);
        }
        if supply >= spec.upkeep {
            self.state = RingState::Running;
            let upkeep = u128::from(spec.upkeep) * u128::from(dt);
            let room = spec.buffer_max_mu - self.buffer;
            let extra = u128::from(supply - spec.upkeep) * u128::from(dt);
            let fill = extra.min(u128::from(room));
            self.buffer += fill as u64;
            (grid + upkeep + fill, upkeep)
        } else {
            let deficit = spec.upkeep - supply;
            let reserve = self.buffer - spec.start_mu;
            let active_ms = reserve.div_ceil(deficit).min(dt);
            let draw = reserve.min(active_ms * deficit);
            let offered = u128::from(active_ms) * u128::from(supply);
            self.buffer -= draw;
            self.state = if self.buffer == spec.start_mu {
                RingState::Paused
            } else {
                RingState::Running
            };
            (grid + offered, offered + u128::from(draw))
        }
    }
}
