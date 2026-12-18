mod common;
use common::*;
use mw_crops::*;
use mw_genome::{Capacity, Dec, Enc, KeyedRoller, Roller};

#[derive(Clone, Debug, PartialEq, Eq)]
struct Trial {
    plot: Plot,
    soil: Soil,
    house: Greenhouse,
    stock: GhStock,
    plots: Vec<PlotEvent>,
    groups: Vec<GhEvent>,
}
impl Trial {
    fn bytes(&self) -> Vec<u8> {
        let mut e = Enc::new();
        self.plot.encode(&mut e);
        self.soil.encode(&mut e);
        self.house.encode(&mut e);
        self.stock.encode(&mut e);
        e.finish()
    }
    fn reload(&mut self) {
        let bytes = self.bytes();
        let mut d = Dec::new(&bytes);
        self.plot = Plot::decode(&mut d).unwrap();
        self.soil = Soil::decode(&mut d).unwrap();
        self.house = Greenhouse::decode(&mut d).unwrap();
        self.stock = GhStock::decode(&mut d).unwrap();
        d.finish().unwrap();
        assert_eq!(self.bytes(), bytes);
    }
}
#[test]
fn split_and_reload_under_changing_conditions() {
    let t = table();
    let mut house = Greenhouse::new(3);
    for i in 0..8 {
        house
            .set_slot(
                i,
                i as u16,
                Traits {
                    growth: i as u8 * 2,
                    ..SEED
                },
                (i as u8 + 1) * 8,
                0,
            )
            .unwrap();
    }
    let initial = Trial {
        plot: Plot::plant(0, SEED, 0),
        soil: Soil::default(),
        house,
        stock: GhStock::default(),
        plots: vec![],
        groups: vec![],
    };
    let mut trials = [initial.clone(), initial.clone(), initial];
    let mut start = 0;
    for event in 0..100 {
        let mut r = KeyedRoller {
            seed: 9,
            subject: 42,
            event,
        };
        let end = start + u64::from(r.next(0)) * 50 + 2;
        let climate = TEMPERATE.shifted((r.next(1) % 5) as i8 - 2, (r.next(2) % 3) as i8 - 1);
        let env = PlotEnv {
            climate,
            watered: r.next(3) < 8000,
            below2: None,
        };
        let pace = if r.next(4) < 5000 { 100 } else { 150 };
        let out = Capacity(u32::from(r.next(5) % 200));
        for (i, run) in trials.iter_mut().enumerate() {
            run.stock.water_micro = u32::from(r.next(6));
            run.stock.fertilizer = u32::from(r.next(7) % 40);
            run.soil.nutrient = u32::from(r.next(8) % 25);
            let mut times = vec![start, end];
            if i != 0 {
                for k in 0..10 {
                    times.push(start + u64::from(r.next(9 + k)) * (end - start) / 10000);
                }
                times.sort();
            }
            for at in times {
                run.plots
                    .extend(run.plot.advance_to(at, &t, &mut run.soil, &env, pace, true));
                run.groups.extend(run.house.advance_to(
                    at,
                    climate,
                    &mut run.stock,
                    &t,
                    pace,
                    &out,
                ));
                if i == 2 {
                    run.reload();
                }
                assert!(run.plot.remainder() < 100000);
                for slot in 0..8 {
                    assert!(run.house.remainder(slot).unwrap() < 100000);
                }
            }
        }
        assert_eq!(
            trials[0], trials[1],
            "changed partition at interval {event}"
        );
        assert_eq!(trials[0], trials[2], "reloaded at interval {event}");
        start = end;
    }
}
