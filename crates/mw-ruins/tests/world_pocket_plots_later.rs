//! 试验地块后期内容组验收：读分片，驱动 `world_pocket_plots_later`。期望值按 Issue 说明列手工推导。

use mw_ruins::world_pocket_plots_later::*;
use std::collections::BTreeSet;

fn data(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../mw-content/data/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

fn shard_ids(text: &str) -> BTreeSet<String> {
    text.split("\"id\": \"")
        .skip(1)
        .map(|s| s[..s.find('"').unwrap()].to_owned())
        .collect()
}

fn plan_ids(text: &str, group: &str) -> BTreeSet<String> {
    let rest = &text[text.find(&format!("\"{group}\": [")).unwrap()..];
    let body = &rest[rest.find('[').unwrap() + 1..];
    body[..body.find(']').unwrap()]
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

#[test]
fn shard_ids_equal_plan() {
    let s = shard_ids(&data("shards/world-pocket-plots-later/shard.json"));
    assert_eq!(
        s,
        plan_ids(&data("shard-plan.json"), "world-pocket-plots-later")
    );
    assert_eq!(s.len(), 12);
    for l in [Layer::Stone, Layer::Dirt, Layer::Sand, Layer::Water] {
        assert!(s.contains(l.id()));
    }
}

#[test]
fn sky_and_weather_do_not_change_rules() {
    for s in [Sky::Day, Sky::Dusk, Sky::Stars] {
        assert!(!sky_changes_rules(s));
    }
    for w in [Weather::Clear, Weather::Rain, Weather::Snow] {
        assert!(!weather_leaks_outside(w));
    }
}

#[test]
fn center_marker_is_half_the_edge() {
    assert_eq!(center_marker([100, 5, -64]), [132, -32]);
}

#[test]
fn layer_editor_limits() {
    let b = |n: usize| vec![(Layer::Stone, 1); n];
    assert_eq!(validate_layers(&b(8)), Ok(8));
    assert_eq!(validate_layers(&b(9)), Err(EditError::TooManyLayers));
    assert_eq!(
        validate_layers(&[(Layer::Dirt, 0)]),
        Err(EditError::ZeroThickness)
    );
    assert_eq!(
        validate_layers(&[(Layer::Sand, 60), (Layer::Water, 5)]),
        Err(EditError::TooTall)
    );
    assert_eq!(
        validate_layers(&[(Layer::Sand, 60), (Layer::Water, 4)]),
        Ok(64)
    );
}

#[test]
fn preset_round_trips_and_void_drops_bands() {
    let p = Preset {
        bands: vec![(Layer::Stone, 3), (Layer::Dirt, 2), (Layer::Water, 1)],
        sky: Sky::Stars,
        weather: Weather::Snow,
        void: false,
    };
    let text = export_preset(&p);
    assert_eq!(text, "s3d2w1|s|n|0");
    assert_eq!(import_preset(&text), Some(p.clone()));
    assert_eq!(effective_bands(&p).len(), 3);
    let v = Preset { void: true, ..p };
    assert!(effective_bands(&v).is_empty());
    assert_eq!(import_preset("x3|d|c|0"), None);
    assert_eq!(import_preset("s0|d|c|0"), None);
    assert_eq!(import_preset("s1|d|c"), None);
}

#[test]
fn relink_keeps_contents_and_reset_clears_devices() {
    let r = relink_door(7, [1, 2, 3]);
    assert!(r.contents_kept && r.plot == 7 && r.door == [1, 2, 3]);
    let st = PlotState {
        devices: 12,
        bands: Some(vec![(Layer::Sand, 2)]),
    };
    let after = reset_plot(&st);
    assert_eq!(
        after,
        PlotState {
            devices: 0,
            bands: None
        }
    );
}
