//! 交给美术的样例造型（docs/design/art/samples/rig）要一直能被读进来。

use mw_scene::voxel::rig::{self, stage::Scene};

#[test]
fn rig_sample_parses() {
    let rigs = rig::parse(include_str!(
        "../../docs/design/art/samples/rig/art_sample.json"
    ))
    .expect("样例造型应能解析");
    let scene = Scene::parse(include_str!("../../docs/design/art/samples/rig/scene.json"))
        .expect("样例场景应能解析");
    assert!(scene.machines.iter().all(|m| rigs.contains_key(&m.rig)));
    assert!(rig::textures(&rigs).iter().all(|t| t.starts_with("rig_")));
}
