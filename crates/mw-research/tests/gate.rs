use mw_research::{judge, Device, Face, Need, Verdict::*};

#[test]
fn every_tier_face_and_process_combination() {
    for tier in 0..=7 {
        for supply_tier in [None].into_iter().chain((0..=7).map(Some)) {
            for accepts_up_to in 0..=7 {
                for power_ok in [false, true] {
                    for process in [Some("cut".to_string()), Some("missing".to_string()), None] {
                        let need = Need {
                            process,
                            device_tier: 2,
                            supply_tier: 2,
                        };
                        let device = Device {
                            processes: vec!["cut".into()],
                            tier,
                            accepts_up_to,
                        };
                        let face = Face {
                            supply_tier,
                            power_ok,
                        };
                        let checks = [
                            (
                                tier >= 2 && need.process.as_deref() != Some("missing"),
                                DeviceMissing,
                            ),
                            (supply_tier >= Some(2), SupplyTierLow),
                            (supply_tier <= Some(accepts_up_to), Overvoltage),
                            (power_ok, PowerShort),
                        ];
                        let expected = checks
                            .into_iter()
                            .find(|(ok, _)| !ok)
                            .map_or(Ok, |(_, why)| why);
                        assert_eq!(judge(&need, &device, &face), expected);
                    }
                }
            }
        }
    }
}
