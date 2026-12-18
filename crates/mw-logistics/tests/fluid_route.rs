use mw_logistics::fluid::{FluidLine, FluidSegment};
use mw_logistics::route::{Arbiter, RoundRobin, Router, ShortestPath, Topology};
use mw_logistics::store::Tank;
use mw_logistics::{Blocked, Cell};

fn tank(f: u32, ml: u32, cap: u32) -> Tank {
    let mut t = Tank::new(cap);
    t.fill(f, ml).unwrap();
    t
}

#[test]
fn tier_zero_pipe_delivers_1000_ml_per_second_after_200_ms() {
    let mut line = FluidLine::new(vec![FluidSegment::tier(0); 3]);
    let (mut src, mut dst) = (tank(1, 10_000, 10_000), Tank::new(10_000));
    line.advance(150, &mut src, &mut dst);
    assert_eq!(dst.amount(), 0);
    line.advance(50, &mut src, &mut dst);
    assert_eq!(dst.amount(), 50);
    line.advance(1_000, &mut src, &mut dst);
    assert_eq!(dst.amount(), 1_050);
    assert_eq!(src.amount() + line.in_transit() + dst.amount(), 10_000);
}

#[test]
fn update_slicing_and_odd_rates_stay_deterministic() {
    let run = |step: u64| {
        let seg = FluidSegment {
            capacity_ml: 700,
            rate_ml_per_s: 1_010,
        };
        let mut line = FluidLine::new(vec![seg; 4]);
        let (mut src, mut dst) = (tank(1, 50_000, 50_000), Tank::new(50_000));
        for _ in 0..(10_000 / step) {
            line.advance(step, &mut src, &mut dst);
        }
        (src.amount(), line.volumes().to_vec(), dst.amount())
    };
    assert_eq!(run(1), run(10_000));
    assert_eq!(run(50), run(250));
}

#[test]
fn full_sink_keeps_fluid_in_the_pipe_and_reports_why() {
    let mut line = FluidLine::new(vec![FluidSegment::tier(0); 2]);
    let (mut src, mut dst) = (tank(1, 5_000, 5_000), Tank::new(300));
    line.advance(20_000, &mut src, &mut dst);
    assert_eq!(dst.amount(), 300);
    assert_eq!(src.amount() + line.in_transit() + 300, 5_000);
    assert_eq!(line.blocked, Some(Blocked::ReceiverFull));
}

#[test]
fn a_second_fluid_is_not_mixed_into_a_loaded_pipe() {
    let mut line = FluidLine::new(vec![FluidSegment::tier(0); 2]);
    let (mut a, mut sink) = (tank(1, 500, 500), Tank::new(50));
    line.advance(100, &mut a, &mut sink);
    let mut b = tank(2, 500, 500);
    line.advance(100, &mut b, &mut sink);
    assert_eq!(b.amount(), 500);
    assert_eq!(line.blocked, Some(Blocked::FluidMismatch));
    assert_eq!(line.fluid(), Some(1));
}

struct Open; // every cell on the integer lattice within |x|,|y|,|z| <= 3
impl Topology for Open {
    fn neighbors(&self, c: Cell, out: &mut Vec<Cell>) {
        for (d, s) in [(0, 1), (0, -1), (1, 1), (1, -1), (2, 1), (2, -1)] {
            let mut n = c;
            n[d] += s;
            if n.iter().all(|v| v.abs() <= 3) {
                out.push(n);
            }
        }
    }
}

#[test]
fn shortest_path_breaks_ties_by_coordinates_and_is_stable() {
    let p = ShortestPath.route(&Open, [0, 0, 0], [1, 1, 0]).unwrap();
    assert_eq!(p, vec![[0, 0, 0], [0, 1, 0], [1, 1, 0]]);
    assert_eq!(p, ShortestPath.route(&Open, [0, 0, 0], [1, 1, 0]).unwrap());
    assert!(ShortestPath.route(&Open, [0, 0, 0], [9, 9, 9]).is_none());
}

#[test]
fn round_robin_cycles_and_remembers_the_pointer() {
    let mut rr = RoundRobin::default();
    let picks: Vec<u32> = (0..5).map(|_| rr.pick(&[2, 5, 9])).collect();
    assert_eq!(picks, [2, 5, 9, 2, 5]);
    // A requester that is not ready is skipped, the pointer moves on.
    assert_eq!(rr.pick(&[2, 9]), 9);
}
