use super::*;
use serde_json::json;

fn templates() -> Templates {
    Templates::parse(
        &json!({"format": 1, "templates": {
            "post": {"params": ["lo", "hi", "tex"], "core": [
                {"from": [{"param": "lo"}, 0, {"param": "lo", "add": 0.5}],
                 "to": [{"param": "hi"}, 16, {"param": "hi"}],
                 "faces": {"all": {"param": "tex"}, "up": "cap"}}]},
            "plate": {"params": ["icon"], "reserved": ["icon"], "boxes": [
                {"from": [0, 0, 0], "to": [1, 1, 1], "faces": {"all": "edge"}}]}
        }})
        .to_string(),
    )
    .unwrap()
}

fn block(params: Value) -> Value {
    json!({"template": "post", "params": params})
}

#[test]
fn parameters_and_half_units_become_world_units() {
    let p = templates()
        .expand(&block(json!({"lo": 5, "hi": 11, "tex": "metal"})))
        .unwrap();
    let b = &p.core[0];
    assert_eq!((b.from, b.to), ([10, 0, 11], [22, 32, 22]));
    assert_eq!(b.faces[2], "cap");
    assert_eq!(b.faces[0], "metal");
}

#[test]
fn same_inputs_give_the_same_boxes() {
    let t = templates();
    let params = json!({"lo": 5, "hi": 11, "tex": "m"});
    assert_eq!(t.expand(&block(params.clone())), t.expand(&block(params)));
}

#[test]
fn quarter_units_and_unknown_templates_and_missing_params_are_errors() {
    let t = templates();
    assert!(t
        .expand(&block(json!({"lo": 5.25, "hi": 11, "tex": "m"})))
        .unwrap_err()
        .contains("0.5"));
    assert!(t
        .expand(&json!({"template": "nope"}))
        .unwrap_err()
        .contains("nope"));
    assert!(t
        .expand(&block(json!({"lo": 5, "hi": 11})))
        .unwrap_err()
        .contains("tex"));
    assert!(t
        .expand(&block(json!({"lo": 11, "hi": 5, "tex": "m"})))
        .unwrap_err()
        .contains("小于"));
}

#[test]
fn reserved_parameters_may_stay_unset() {
    assert_eq!(
        templates()
            .expand(&json!({"template": "plate", "params": {}}))
            .unwrap()
            .boxes
            .len(),
        1
    );
}

#[test]
fn face_keys_resolve_by_priority() {
    let p = templates()
        .expand(
            &json!({"boxes": [{"from": [0, 0, 0], "to": [1, 1, 1], "faces": {
            "all": "a", "side": "s", "front": "f", "up": "u", "east": "e"}}]}),
        )
        .unwrap();
    // +x east, -x side, +y up, -y all, +z side, -z front.
    assert_eq!(
        p.boxes[0].faces,
        ["e", "s", "u", "a", "s", "f"].map(String::from)
    );
}

#[test]
fn a_box_can_lean_and_a_shape_can_be_turned() {
    let parts = json!({"rotate_y": 1, "boxes": [{
        "from": [6, 0, 6], "to": [10, 13, 10], "faces": {"all": "t"},
        "tilt": {"dir": "south", "deg": 25, "pivot": [8, 0, 8], "shift": [0, 3, -5.5]}}]});
    let spec = Templates::default().expand(&parts).unwrap();
    assert_eq!(spec.turns, 1);
    let t = spec.boxes[0].tilt.unwrap();
    assert_eq!(
        (t.dir, t.deg, t.pivot, t.shift),
        (2, 25, [16, 0, 16], [0, 6, -11])
    );
}

#[test]
fn a_bad_tilt_is_rejected() {
    for tilt in [
        json!({"dir": "up", "deg": 10, "pivot": [8, 0, 8], "shift": [0, 0, 0]}),
        json!({"dir": "north", "deg": 80, "pivot": [8, 0, 8], "shift": [0, 0, 0]}),
        json!({"dir": "north", "deg": 10, "pivot": [8, 0, 8], "shift": [0, 0.25, 0]}),
    ] {
        let parts = json!({"boxes": [{"from": [0, 0, 0], "to": [4, 4, 4],
            "faces": {"all": "t"}, "tilt": tilt}]});
        assert!(Templates::default().expand(&parts).is_err());
    }
}

#[test]
fn a_box_can_be_marked_as_the_light() {
    let with = |glow: Value| {
        json!({"boxes": [
            {"from": [0, 0, 0], "to": [4, 4, 4], "faces": {"all": "t"}, "glow": glow},
            {"from": [4, 0, 0], "to": [8, 4, 4], "faces": {"all": "t"}}]})
    };
    let spec = Templates::default().expand(&with(json!(true))).unwrap();
    assert_eq!([spec.boxes[0].glow, spec.boxes[1].glow], [true, false]);
    assert!(Templates::default().expand(&with(json!(1))).is_err());
}
