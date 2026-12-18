use mw_reactor::fission::*;

fn board(rods: &[(usize, usize)], sinks: &[(usize, usize)], mods: &[(usize, usize)]) -> Layout {
    let mut l = Layout::default();
    for (positions, kind) in [
        (rods, Cell::Rod),
        (sinks, Cell::Sink),
        (mods, Cell::Moderator),
    ] {
        for &(r, c) in positions {
            l.cells[r][c] = kind
        }
    }
    l
}

fn dense(cooling: bool) -> Layout {
    let sinks = [
        (0, 1),
        (0, 2),
        (1, 0),
        (2, 0),
        (3, 1),
        (3, 2),
        (1, 3),
        (2, 3),
    ];
    board(
        &[(1, 1), (1, 2), (2, 1), (2, 2)],
        if cooling { &sinks } else { &[] },
        &[],
    )
}

#[test]
fn placement_rates_and_unused_cooling() {
    let mut core = Core::new(board(&[(2, 2)], &[(1, 2), (3, 2), (2, 1), (2, 3)], &[]));
    let r = core.current_rates();
    assert_eq!((r.power_x2, r.shell_heat_x24), (40, -28 * 24));
    assert_eq!(r.sink_load[1][2], 3);
    let step = core.advance(1000);
    assert_eq!(step.discarded_cooling_x24, 28_000 * 24);
    assert_eq!(core.shell_mheat(), 0);
    let pair = board(
        &[(2, 1), (2, 2)],
        &[(1, 1), (3, 1), (2, 0), (1, 2), (3, 2), (2, 3)],
        &[],
    );
    let r = Core::new(pair).current_rates();
    assert_eq!(
        (r.power_x2, r.rod_heat[2][1], r.sink_load[1][2]),
        (120, 24, 8)
    );
    let slowed = board(&[(2, 2)], &[(2, 1), (2, 3)], &[(1, 2), (3, 2)]);
    let r = Core::new(slowed).current_rates();
    assert_eq!(
        (r.power_x2, r.rod_heat[2][2], r.sink_load[2][3]),
        (60, 12, 6)
    );
    let mut sparse = Layout {
        cells: [[Cell::Sink; 5]; 5],
    };
    for (r, c) in [(1, 1), (1, 3), (3, 1), (3, 3)] {
        sparse.cells[r][c] = Cell::Rod
    }
    assert_eq!(preview(&sparse).avg_power_x100, 8_000);
    assert!(preview(&sparse).cycle.is_none());
}

#[test]
fn preview_predicts_real_cycle_and_preserves_hysteresis() {
    let l = dense(true);
    let p = preview(&l);
    assert_eq!((p.power, p.heat_in, p.avg_power_x100), (160, 64, 8_889));
    assert_eq!(
        p.cycle,
        Some(Cycle {
            full_ms: 15000,
            derated_ms: 120000
        })
    );
    let mut c = Core::new(l);
    assert_eq!(c.next_event_ms(), Some(75_000));
    assert_eq!(c.advance(75_000).events, [Event::Derated]);
    assert_eq!(c.advance(60_000).mode, Mode::Derated);
    assert_eq!(c.shell_mheat(), 4_320_000);
    let mut restored = Core::decode(&c.encode()).unwrap();
    assert_eq!(restored.mode(), Mode::Derated);
    assert_eq!(restored.advance(60_000).events, [Event::Recovered]);
    assert_eq!(restored.advance(15_000).events, [Event::Derated]);
    assert_eq!(
        restored.life_half_ms(1, 1),
        Some(ROD_LIFE_HALF_MS - 300_000)
    );
}

#[test]
fn first_integer_threshold_keeps_overshoot_and_no_cooling_latches() {
    let mut c = Core::new(dense(false));
    c.advance(33_333);
    assert_eq!(c.shell_mheat(), 4_799_952);
    assert_eq!(c.advance(1).events, [Event::Derated]);
    assert_eq!(c.shell_mheat(), 4_800_096);
    assert_eq!(c.advance(39_999).events, [Event::Stopped, Event::NoCooling]);
    assert_eq!(c.shell_mheat(), 7_680_024);
    assert_eq!(c.next_event_ms(), None);
    let copy = c.clone();
    assert_eq!(c.advance(u64::MAX).energy_mu, 0);
    assert_eq!(copy, c);
}

#[test]
fn manual_pause_restart_and_spent_rods() {
    let mut c = Core::new(board(&[(2, 2)], &[(1, 2), (3, 2), (2, 1), (2, 3)], &[]));
    c.set_manual_stop(true);
    assert_eq!(c.advance(1_000).energy_mu, 0);
    c.set_manual_stop(false);
    assert_eq!(c.next_event_ms(), Some(7_200_000));
    assert!(!c.take_spent(2, 2));
    let step = c.advance(7_200_000);
    assert_eq!(step.events, [Event::RodSpent { row: 2, col: 2 }]);
    assert_eq!(step.energy_mu, 144_000_000);
    assert!(c.take_spent(2, 2));
    assert_eq!(c.layout().cells[2][2], Cell::Empty);
    assert!(!c.take_spent(2, 2));
    assert_eq!(c.advance(u64::MAX).energy_mu, 0);
    c.load_rod(2, 2, 3);
    assert_eq!(c.next_event_ms(), Some(2));
}

#[test]
fn stopped_shell_with_a_sink_cools_then_restarts() {
    let mut l = dense(false);
    l.cells[0][1] = Cell::Sink;
    let mut c = Core::new(l);
    for event in [Event::Derated, Event::Stopped, Event::Restarted] {
        let dt = c.next_event_ms().unwrap();
        c.advance(dt - 1);
        assert_eq!(c.advance(1).events, [event]);
    }
    assert!(c.shell_mheat() <= 1_920_000);
    assert_eq!(c.mode(), Mode::Full);
}

#[test]
fn exhaustion_changes_neighbor_power_and_preserves_half_units() {
    let mut c = Core::new(dense(true));
    c.advance(75_000);
    c.load_rod(1, 1, 1);
    let s = c.advance(1);
    assert_eq!(s.events, [Event::RodSpent { row: 1, col: 1 }]);
    assert_eq!(c.current_rates().rod_power[1][2], 30);
    let mut l = dense(true);
    l.cells[0][1] = Cell::Moderator;
    let mut c = Core::new(l);
    c.advance(c.next_event_ms().unwrap());
    assert_eq!(c.advance(1).energy_mu, 82);
    assert_eq!(Core::decode(&c.encode()).unwrap().advance(1).energy_mu, 83);
}
