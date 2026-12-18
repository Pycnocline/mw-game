use mw_reactor::fission::*;
use std::collections::BTreeMap;

// Visit each board once, choosing rods first and then moderators from the
// remaining cells. With <=3 fresh rods the first 20s cannot reach a thermal
// threshold or exhaust fuel. Equal full rates imply identical trajectories
// over that interval. Reuse a one-ms trajectory per distinct rate pair.
#[derive(Default)]
struct Boards {
    count: u64,
    trajectories: BTreeMap<(u64, i64), u64>,
}
impl Boards {
    fn visit(&mut self, l: &mut Layout, pos: usize, rods: usize, mods: usize) {
        if rods == 0 && mods == 0 {
            self.count += 1;
            let p = preview(l);
            assert!(p.power <= 3 * (20 + 10 * 2 + 5 * 2));
            let mut c = Core::new(l.clone());
            let rates = c.current_rates();
            assert!(c.next_event_ms().is_none_or(|t| t > 20_000));
            let expected = self
                .trajectories
                .entry((rates.power_x2, rates.shell_heat_x24))
                .or_insert_with(|| {
                    let mut sample = c.clone();
                    (0..20_000).map(|_| sample.advance(1).energy_mu).sum()
                });
            assert_eq!(p.power * 20_000, *expected);
            assert_eq!(c.advance(20_000).energy_mu, *expected);
            return;
        }
        for i in pos..25 {
            if l.cells[i / 5][i % 5] != Cell::Empty {
                continue;
            }
            if rods > 0 {
                l.cells[i / 5][i % 5] = Cell::Rod;
                self.visit(l, if rods == 1 { 0 } else { i + 1 }, rods - 1, mods);
            } else {
                l.cells[i / 5][i % 5] = Cell::Moderator;
                self.visit(l, i + 1, 0, mods - 1);
            }
            l.cells[i / 5][i % 5] = Cell::Empty;
        }
    }
}

#[test]
#[ignore = "exhaustive release probe"]
fn all_positions_with_up_to_three_rods_and_two_moderators() {
    let mut all = Boards::default();
    for rods in 0..=3 {
        for mods in 0..=2 {
            all.visit(&mut Layout::default(), 0, rods, mods)
        }
    }
    // Sum C(25,r) * (1+(25-r)+C(25-r,2)), r=0..3.
    assert_eq!(all.count, 326 + 25 * 301 + 300 * 277 + 2300 * 254);
}

#[test]
#[ignore = "full lifetime release probe"]
fn every_millisecond_matches_a_single_advance() {
    let mut l = Layout::default();
    l.cells[2][2] = Cell::Rod;
    l.cells[2][1] = Cell::Sink;
    l.cells[2][3] = Cell::Sink;
    let mut fast = Core::new(l);
    let mut slow = fast.clone();
    let step = fast.advance(7_200_000);
    let mut energy = 0;
    for _ in 0..7_200_000 {
        energy += slow.advance(1).energy_mu
    }
    assert_eq!(energy, step.energy_mu);
    assert_eq!(slow, fast);
}

#[test]
#[ignore = "long release boundary checks"]
fn dense_hot_and_cold_starts_match_millisecond_reference() {
    use mw_reactor::{enriched::*, fusion::*};
    for cooled in [true, false] {
        let mut layout = Layout::default();
        for (r, c) in [(1, 1), (1, 2), (2, 1), (2, 2)] {
            layout.cells[r][c] = Cell::Rod
        }
        if cooled {
            for (r, c) in [
                (0, 1),
                (0, 2),
                (1, 0),
                (2, 0),
                (3, 1),
                (3, 2),
                (1, 3),
                (2, 3),
            ] {
                layout.cells[r][c] = Cell::Sink;
            }
        }
        let mut fast = Core::new(layout);
        let mut slow = fast.clone();
        let step = fast.advance(210_000);
        let mut energy = 0;
        let mut events = Vec::new();
        for _ in 0..210_000 {
            let s = slow.advance(1);
            energy += s.energy_mu;
            events.extend(s.events);
        }
        assert_eq!((energy, events), (step.energy_mu, step.events));
        assert_eq!(slow, fast);
    }
    let mut reactor = Reactor::new(0, false);
    *reactor.tanks_mut() = Tanks {
        fuel_ul: 1_000_000,
        coolant_ul: 1_000_000,
        waste_room_ul: 40_000,
        booster_ul: 0,
    };
    let mut check = reactor.clone();
    let output = reactor.advance(100_000, 2430, 25_000);
    let energy: u64 = (0..100_000)
        .map(|_| check.advance(1, 2430, 25_000).energy_mu)
        .sum();
    assert_eq!(energy, output.energy_mu);
    assert_eq!(reactor, check);
    let mut ring = Ring::new(
        0,
        Recipe {
            in_a_ml: 10,
            in_b_ml: 10,
            time_ms: 2000,
            plasma_ml: 10,
        },
    );
    let mut check = ring.clone();
    for (dt, rate) in [(500_000, 4860), (150_000, 0), (60_000, 5000)] {
        let out = ring.advance(dt, rate, 1000, 1000);
        let (mut grid, mut plasma) = (0, 0);
        for _ in 0..dt {
            let s = check.advance(1, rate, 1000, 1000);
            grid += s.grid_in_mu;
            plasma += s.plasma_ml_out;
        }
        assert_eq!((grid, plasma), (out.grid_in_mu, out.plasma_ml_out));
        assert_eq!(ring, check);
    }
}
