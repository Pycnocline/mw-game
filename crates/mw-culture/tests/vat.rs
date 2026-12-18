use mw_culture::*;
use mw_genome::{Capacity, Dec, Enc, KeyedRoller, Roller, Space};
use std::collections::BTreeMap;

fn rules() -> VatRules {
    VatRules::from_json(include_str!("fixtures/strains.json")).unwrap()
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Io {
    supplied: bool,
    temp: u8,
    power: u32,
    space: Capacity,
    stock: BTreeMap<String, u32>,
}
impl Default for Io {
    fn default() -> Self {
        Self {
            supplied: true,
            temp: 2,
            power: 128,
            space: Capacity(100),
            stock: ["fruit_puree", "water", "tailings", "honey", "biomass"]
                .into_iter()
                .map(|k| (k.into(), 100))
                .collect(),
        }
    }
}
impl VatIo for Io {
    fn power_w(&self) -> u32 {
        self.power
    }
    fn region_temp(&self) -> u8 {
        self.temp
    }
    fn nutrient_supplied(&self) -> bool {
        self.supplied
    }
    fn space(&self) -> &dyn Space {
        &self.space
    }
    fn have(&self, k: &str) -> u32 {
        self.stock[k]
    }
    fn take(&mut self, k: &str, n: u32) -> bool {
        let have = self.stock.get_mut(k).unwrap();
        if *have < n {
            return false;
        }
        *have -= n;
        true
    }
}
fn reload(v: &Vat) -> Vat {
    let mut e = Enc::new();
    v.encode(&mut e);
    let bytes = e.finish();
    let mut d = Dec::new(&bytes);
    let next = Vat::decode(&mut d).unwrap();
    d.finish().unwrap();
    next.encode(&mut e);
    assert_eq!(e.finish(), bytes);
    next
}

#[test]
fn hand_cycles_use_local_band_and_no_power() {
    let mut v = Vat::new(true);
    v.inoculate("yeast", 0).unwrap();
    v.set_target_temp(Some(3));
    let mut io = Io {
        power: 0,
        ..Io::default()
    };
    let r = rules();
    assert_eq!(v.power_need(&r, &io), 0);
    assert_eq!(
        [0, 1, 2, 3].map(|x| fit_percent(x, 3)),
        [None, Some(50), Some(75), Some(100)]
    );
    assert_eq!(
        v.advance_to(480000, &r, &mut io).produced,
        [("ethanol".into(), 1)]
    );
    assert_eq!(v.remainder("yeast", "ethanol"), 50000);
    assert_eq!(
        v.advance_to(960000, &r, &mut io).produced,
        [("ethanol".into(), 2)]
    );
    assert_eq!(v.remainder("yeast", "ethanol"), 0);
}

#[test]
fn colony_times_reset_and_zero_is_terminal() {
    let mut c = Colony::inoculated(0);
    assert_eq!(c.amount, 10);
    for (i, n) in [(1, 20), (2, 40), (3, 80), (4, 160)] {
        c.advance_to(i * 30000, true, 160);
        assert_eq!(c.amount, n);
    }
    c.advance_to(200000, true, 160);
    let mut resumed = c.clone();
    for (i, n) in [(1, 80), (2, 40), (3, 20)] {
        c.advance_to(200000 + i * 60000, false, 160);
        assert_eq!(c.amount, n);
    }
    resumed.advance_to(300000, false, 160);
    resumed.advance_to(329999, true, 160);
    assert_eq!(resumed.amount, 80);
    resumed.advance_to(330000, true, 160);
    assert_eq!(resumed.amount, 160);
    c.advance_to(900000, false, 160);
    c.advance_to(u64::MAX, true, 160);
    assert_eq!(c.amount, 0);
}

#[test]
fn group_size_and_energy_are_locked_until_completion() {
    let mut v = Vat::new(false);
    v.inoculate("yeast", 0).unwrap();
    let r = rules();
    let mut io = Io::default();
    v.advance_to(60000, &r, &mut io);
    assert_eq!((v.colony(), io.have("fruit_puree")), (40, 96));
    v.advance_to(120000, &r, &mut io);
    assert_eq!(v.colony(), 160);
    assert_eq!(
        v.advance_to(180000, &r, &mut io).produced,
        [("ethanol".into(), 1)]
    );
    assert_eq!(io.have("water"), 80);
    let mut changed = reload(&v);
    let mut other = io.clone();
    assert_eq!(
        v.advance_to(300000, &r, &mut io).produced,
        [("ethanol".into(), 6)]
    );
    assert_eq!(v.remainder("yeast", "ethanol"), 50000);
    changed.set_target_temp(Some(3));
    assert_eq!(changed.power_need(&r, &other), 16);
    other.power = 0;
    assert_eq!(changed.advance_to(200000, &r, &mut other).power_ms, 0);
    other.power = 24;
    let got = changed.advance_to(320000, &r, &mut other);
    assert_eq!(got.power_ms, 16 * 120000);
    assert_eq!(got.produced, [("ethanol".into(), 6)]);
    assert_eq!(changed.power_need(&r, &other), 24);
}

#[test]
fn tailings_return_and_fractional_residue_preserve_mass() {
    let mut r = rules();
    r.colony_cap = 40;
    for temp in [2, 3] {
        let mut io = Io {
            temp,
            ..Io::default()
        };
        let mut v = Vat::new(false);
        v.inoculate("leach", 0).unwrap();
        let got = v.advance_to(360000, &r, &mut io);
        let n = |k: &str| {
            got.produced
                .iter()
                .find(|(id, _)| id == k)
                .map_or(0, |v| v.1)
        };
        let rem = v.remainder("leach", "leach_residue");
        assert_eq!(
            30 * n("metal_dust") + 120 * (n("leach_residue") + n("tailings")) + 120 * rem / 100000,
            480
        );
        if temp == 3 {
            assert_eq!(
                (n("metal_dust"), n("leach_residue"), n("tailings"), rem),
                (8, 2, 0, 0)
            );
        } else {
            assert_eq!(
                (n("metal_dust"), n("leach_residue"), n("tailings"), rem),
                (6, 1, 1, 50000)
            );
            let mut v = reload(&v);
            let got = v.advance_to(660000, &r, &mut io);
            assert!(got.produced.contains(&("leach_residue".into(), 2)));
            assert_eq!(v.remainder("leach", "leach_residue"), 0);
        }
    }
}

#[test]
fn preflight_and_exclusive_strain_slot() {
    let r = rules();
    let mut v = Vat::new(false);
    v.inoculate("leach", 0).unwrap();
    assert!(v.inoculate("yeast", 0).is_err());
    let mut io = Io {
        temp: 0,
        ..Io::default()
    };
    let got = v.advance_to(60000, &r, &mut io);
    assert_eq!(got.stall, Some(VatStall::Temp { below: 3 }));
    assert_eq!(got.power_ms, 0);
    io.temp = 3;
    io.space = Capacity(9);
    assert_eq!(
        v.advance_to(60000, &r, &mut io).stall,
        Some(VatStall::Space(vec![("*".into(), 1)]))
    );
    assert_eq!(io.have("tailings"), 100);
    io.space = Capacity(10);
    v.advance_to(60000, &r, &mut io);
    assert!(v.remove_strain().is_err());
    v.advance_to(360000, &r, &mut io);
    assert_eq!(v.remove_strain().unwrap(), "leach");
    v.inoculate("yeast", 360000).unwrap();
    assert_eq!(v.colony(), 10);
}

#[test]
fn random_supply_environment_and_reload_match_bulk() {
    let r = rules();
    let mut v = Vat::new(false);
    v.inoculate("yeast", 0).unwrap();
    let mut other = v.clone();
    let mut now = 0;
    for event in 0..90 {
        let mut roll = KeyedRoller {
            seed: 45,
            subject: 9,
            event,
        };
        let mut io = Io {
            temp: (roll.next(0) % 5) as u8,
            power: u32::from(roll.next(1) % 40),
            supplied: roll.next(2) < 9000,
            ..Io::default()
        };
        let mut mirror = io.clone();
        let end = now + u64::from(roll.next(3)) * 50;
        let a = v.advance_to(end, &r, &mut io);
        let mut amount = 0;
        let mut power = 0;
        for at in [now, now + (end - now) / 2, end] {
            let b = other.advance_to(at, &r, &mut mirror);
            power += b.power_ms;
            amount += b.produced.iter().map(|p| p.1).sum::<u32>();
            other = reload(&other);
        }
        assert_eq!(a.power_ms, power);
        assert_eq!(a.produced.iter().map(|p| p.1).sum::<u32>(), amount);
        assert_eq!(io, mirror);
        assert_eq!(v, other);
        now = end;
    }
}
