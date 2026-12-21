//! 蜂箱数据里的十七种后期蜂种与规则库登记表逐项一致：来源、条件、产出和气候中心。
use mw_crops::bio_cls_comb_later::{Cond, Origin, COMB_TABLE};
use mw_genome::{Climate, SiteView};
use mw_husbandry::BeeRules;
use std::collections::BTreeSet;

struct Site {
    humid: u8,
    near: BTreeSet<&'static str>,
    ethanol: u32,
}
impl SiteView for Site {
    fn climate(&self) -> Climate {
        Climate {
            temp: 2,
            humid: self.humid,
        }
    }
    fn block_within(&self, b: &str, _: u8) -> bool {
        self.near.contains(b)
    }
    fn fluid_micro(&self, _: &str) -> u32 {
        self.ethanol
    }
    fn region(&self) -> &str {
        "plain"
    }
}

fn rules() -> BeeRules {
    BeeRules::from_json(include_str!("../data/bees.json")).unwrap()
}
fn short(id: &str) -> &str {
    match id {
        "原野" => "field",
        "林荫" => "shade",
        "花蜜" => "nectar",
        other => other.strip_prefix("base:comb_").unwrap(),
    }
}
#[test]
fn every_late_species_matches_the_registry() {
    let r = rules();
    for s in COMB_TABLE {
        let name = short(s.id);
        let ix = r.schema.allele(0, name).expect(name);
        let row = &r.species[ix as usize];
        assert_eq!(
            (row.center.temp, row.center.humid),
            (s.center.temp, s.center.humid),
            "{name}"
        );
        let comb = row.products.iter().find(|p| p.item == s.id).unwrap();
        assert_eq!(comb.rate_milli, s.comb_milli, "{name}");
        let propolis = row.products.iter().find(|p| p.item == "base:propolis");
        assert_eq!(
            propolis.map_or(0, |p| p.rate_milli),
            s.propolis_milli,
            "{name}"
        );
    }
}

#[test]
fn mutations_need_their_conditions_and_land_on_the_registered_species() {
    let r = rules();
    for s in COMB_TABLE {
        let Origin::Mutation { a, b, chance_bp } = s.origin else {
            continue;
        };
        let name = short(s.id);
        let mut ok = Site {
            humid: 0,
            near: BTreeSet::new(),
            ethanol: 0,
        };
        for c in s.conds {
            match *c {
                Cond::HumidAtLeast(h) => ok.humid = ok.humid.max(h),
                Cond::Near(blk) => {
                    ok.near.insert(blk);
                }
                Cond::TankHas(_) => ok.ethanol = 1_000_000,
            }
        }
        let species = r.schema.allele(0, name).unwrap();
        let rule = r
            .mutations
            .rules
            .iter()
            .find(|m| m.result == species)
            .unwrap_or_else(|| panic!("{name} has no rule"));
        assert_eq!(rule.chance, chance_bp, "{name}");
        let pair = (
            r.schema.allele(0, short(a)).unwrap(),
            r.schema.allele(0, short(b)).unwrap(),
        );
        assert!(rule.matches(pair), "{name} parents");
        assert!(
            rule.missing(&ok).is_empty(),
            "{name} blocked on its own site"
        );
        let bare = Site {
            humid: 0,
            near: BTreeSet::new(),
            ethanol: 0,
        };
        assert_eq!(rule.missing(&bare).is_empty(), s.conds.is_empty(), "{name}");
    }
}
