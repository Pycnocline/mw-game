//! 分类表自身的约束：标识不重复，每个场景和类别都有两份语言文本。

use std::collections::HashSet;

const LANGS: [&str; 2] = [
    include_str!("../../../assets/packs/default/lang/zh_cn.txt"),
    include_str!("../../../assets/packs/default/lang/en_us.txt"),
];

fn has(lang: &str, key: &str) -> bool {
    lang.lines()
        .any(|l| l.split_once(" = ").is_some_and(|(k, _)| k == key))
}

#[test]
fn every_entry_is_unique_and_named() {
    let mut seen = HashSet::new();
    let mut keys = Vec::new();
    for group in mw_trials::GROUPS {
        assert!(!group.trials.is_empty(), "{}", group.id);
        keys.push(format!("ui.trial.group.{}.name", group.id));
        keys.push(format!("ui.trial.group.{}.desc", group.id));
    }
    for trial in mw_trials::all() {
        assert!(seen.insert(trial.id), "重复的场景：{}", trial.id);
        for part in ["name", "desc", "hint"] {
            keys.push(format!("ui.trial.{}.{part}", trial.id));
        }
    }
    for key in keys {
        assert!(LANGS.iter().all(|l| has(l, &key)), "缺语言条目：{key}");
    }
}
