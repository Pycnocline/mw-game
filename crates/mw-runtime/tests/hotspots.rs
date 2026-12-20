//! tick 热点检测：开关不改变模拟结果，Top 区域与站点指向故意放慢的机器。
#![cfg(feature = "telemetry")]

use mw_runtime::sites::{Site, Sites};
use mw_runtime::{BuildError, Builder, Module, ModuleSet, RawCmd, RegionGrid, World, WorldConfig};
use mw_telemetry::Telemetry;
use std::num::NonZeroU64;

#[derive(Clone)]
struct Mill {
    acc: u64,
    spin: u64,
}

impl Site for Mill {
    const ID: &'static str = "base:mill";
    type View = u64;
    fn place(args: &[&str]) -> Result<Self, String> {
        Ok(Self {
            acc: 1,
            spin: args[0].parse().map_err(|_| "spin")?,
        })
    }
    fn edit(&mut self, _: &str, _: &[&str]) -> Result<Vec<u8>, String> {
        Ok(vec![])
    }
    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        NonZeroU64::new(50)
    }
    fn advance(&mut self, from: u64, to: u64, _: u64) -> bool {
        let mut h = self.acc ^ to ^ from;
        for _ in 0..self.spin {
            h = std::hint::black_box(h.wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(13));
        }
        self.acc = h;
        true
    }
    fn view(&self) -> u64 {
        self.acc
    }
    fn encode(&self) -> Vec<u8> {
        [self.acc.to_le_bytes(), self.spin.to_le_bytes()].concat()
    }
    fn decode(b: &[u8]) -> Result<Self, String> {
        Ok(Self {
            acc: u64::from_le_bytes(b[..8].try_into().map_err(|_| "len")?),
            spin: u64::from_le_bytes(b[8..16].try_into().map_err(|_| "len")?),
        })
    }
}

struct MillMod(bool);
impl Module for MillMod {
    fn id(&self) -> &'static str {
        "base:mills"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let s = Sites::<Mill>::new(b.seed());
        b.system(if self.0 {
            s.sharded(RegionGrid::new(2), 1)
        } else {
            s
        })
    }
}

fn run(sharded: bool, threads: usize, hub: Option<&Telemetry>) -> (u64, World) {
    let mut set = ModuleSet::new();
    set.add(MillMod(sharded));
    let cfg = WorldConfig {
        tick_ms: 50,
        threads,
        seed: 3,
    };
    let mut w = set.build(cfg).unwrap();
    if let Some(h) = hub {
        w.set_telemetry(h.clone());
    }
    for (op, i) in (1u64..).zip(0..60i32) {
        let (x, z) = (i * 7 - 200, i * 11 - 300);
        let spin = if i == 17 { 4_000_000 } else { 100 };
        let rev = w.revision("base:mill").unwrap();
        w.submit(RawCmd {
            player: 1,
            op,
            expected_revision: rev,
            target: "base:mill".into(),
            payload: format!("place {x} 0 {z} {spin}").into_bytes(),
        })
        .unwrap();
    }
    w.advance(500).unwrap();
    (w.digest(), w)
}

fn check(sharded: bool, threads: usize) {
    let (plain, _) = run(sharded, threads, None);
    let hub = Telemetry::new(16, 16);
    hub.hotspots().set_enabled(true);
    hub.hotspots().set_sample_every(1);
    let (watched, _) = run(sharded, threads, Some(&hub));
    assert_eq!(plain, watched, "开启检测不得改变模拟结果");
    let r = hub.hotspots().report(3);
    assert_eq!(r["systems"][0]["system"], "base:mill");
    let slow = (17 * 7 - 200, 0, 17 * 11 - 300);
    let ints = |v: &mw_telemetry::hotspot::Value| -> Vec<i64> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_i64().unwrap())
            .collect()
    };
    assert_eq!(
        ints(&r["sites"][0]["pos"]),
        [slow.0, slow.1, slow.2].map(i64::from)
    );
    let rx = (slow.0 >> 6, slow.2 >> 6);
    assert_eq!(
        ints(&r["regions"][0]["region"]),
        [rx.0, rx.1].map(i64::from)
    );
    assert!(r["sites"][0]["calls"].as_u64().unwrap() >= 5);
}

#[test]
fn flat_hotspots_point_at_slow_machine() {
    check(false, 1);
}

#[test]
fn sharded_hotspots_point_at_slow_machine_with_threads() {
    check(true, 4);
}

#[test]
fn disabled_records_nothing() {
    let hub = Telemetry::new(16, 16);
    run(true, 2, Some(&hub));
    let r = hub.hotspots().report(3);
    assert_eq!(r["ticks"], 0);
    assert!(r["systems"].as_array().unwrap().is_empty());
}
