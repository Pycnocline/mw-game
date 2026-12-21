//! 世界零散条目后期组玩法验收：读分片，驱动 `world_misc_later`。期望值按 Issue 说明列手工推导。

mod world_misc_later {
    mod extractor;
    mod habitat;
    mod reef;
    mod region;
    mod rig;
    mod vents;
}

use std::collections::BTreeSet;

fn shard_path(name: &str) -> String {
    format!("{}/../mw-content/data/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn ids(text: &str) -> BTreeSet<String> {
    text.split("\"id\": \"")
        .skip(1)
        .map(|s| s[..s.find('"').unwrap()].to_owned())
        .collect()
}

fn plan(text: &str, group: &str) -> BTreeSet<String> {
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
    let s = std::fs::read_to_string(shard_path("shards/world-misc-later/shard.json")).unwrap();
    let p = std::fs::read_to_string(shard_path("shard-plan.json")).unwrap();
    assert_eq!(ids(&s), plan(&p, "world-misc-later"));
    assert_eq!(ids(&s).len(), 43);
    assert!(std::path::Path::new(&shard_path("shards/world-misc-later/README.md")).is_file());
}
