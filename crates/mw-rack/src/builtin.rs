//! 游戏自带的定制机和软件。数值都是暂定的。

use crate::{Appliance, Catalog, Effect, Row, Software, Source};

fn appliance(id: &str, power: u32, effects: &[(Effect, u32)]) -> Appliance {
    Appliance {
        id: id.into(),
        power,
        effects: effects.to_vec(),
    }
}

fn software(id: &str, rows: &[(Effect, Source, [u32; 3])]) -> Software {
    Software {
        id: id.into(),
        rows: rows
            .iter()
            .map(|&(effect, source, values)| Row {
                effect,
                source,
                values,
            })
            .collect(),
    }
}

impl Catalog {
    /// 游戏自带的全部定制机和软件。
    pub fn builtin() -> Self {
        use Effect::*;
        use Source::{Cpu, Memory};
        let mut c = Catalog::new();
        let appliances = [
            appliance("base:index_unit", 6, &[(IndexPoints, 2)]),
            appliance("base:cache_unit", 5, &[(CacheKinds, 8)]),
            appliance("base:process_unit_1", 3, &[(Slots, 1)]),
            appliance("base:process_unit_2", 5, &[(Slots, 2)]),
            appliance("base:process_unit_4", 9, &[(Slots, 4)]),
            appliance("base:process_unit_8", 17, &[(Slots, 8)]),
            appliance("base:load_unit", 8, &[(GridRules, 4), (GridReactTicks, 20)]),
            appliance(
                "base:forecast_unit",
                8,
                &[(ForecastMinutes, 2), (ForecastEveryTicks, 200)],
            ),
            appliance("base:camera_unit", 8, &[(CameraFeeds, 4), (CameraFps, 1)]),
        ];
        for a in appliances {
            c.add_appliance(a).expect("builtin appliance");
        }
        let programs = [
            software(
                "base:order_scheduler",
                &[(Units, Cpu, [8, 16, 32]), (Slots, Memory, [2, 4, 8])],
            ),
            software("base:indexer", &[(IndexPoints, Cpu, [2, 4, 12])]),
            software("base:cache", &[(CacheKinds, Memory, [8, 16, 24])]),
            software(
                "base:load_scheduler",
                &[
                    (GridRules, Memory, [4, 8, 16]),
                    (GridReactTicks, Cpu, [20, 5, 1]),
                ],
            ),
            software(
                "base:forecaster",
                &[
                    (ForecastMinutes, Memory, [2, 5, 10]),
                    (ForecastEveryTicks, Cpu, [200, 40, 10]),
                ],
            ),
            software(
                "base:recorder",
                &[
                    (CameraFeeds, Memory, [4, 8, 16]),
                    (CameraFps, Cpu, [1, 2, 5]),
                ],
            ),
        ];
        for s in programs {
            c.add_software(s).expect("builtin software");
        }
        c
    }
}
