use mw_research::{reach, Recipe};

fn ids(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|s| s.to_string()).collect()
}

fn recipe(id: &str, inputs: &[&str], tools: &[&str], outputs: &[&str]) -> Recipe {
    Recipe {
        id: id.into(),
        inputs: ids(inputs),
        tools: ids(tools),
        outputs: ids(outputs),
    }
}

#[test]
fn first_board_removes_bootstrap_loop() {
    let start = ids(&["板材", "机壳", "手工工具"]);
    let recipes = [
        recipe("R1", &["板材", "板材"], &["手工工具"], &["控制板"]),
        recipe("R2", &["控制板", "机壳"], &[], &["制板机"]),
        recipe("R3", &["板材"], &["制板机"], &["控制板"]),
    ];
    let blocked = reach(&start, &recipes[1..]);
    assert_eq!(blocked.stuck, ["R2", "R3"]);
    assert_eq!(blocked.cycles, [["控制板", "制板机"]]);
    assert_eq!(
        reach(&start, &[recipes[2].clone(), recipes[1].clone()]),
        blocked
    );
    let solved = reach(&start, &recipes);
    assert_eq!(solved.craftable, ["R1", "R2", "R3"]);
    assert!(solved.cycles.is_empty() && solved.stuck.is_empty());
    assert!(solved.items.contains(&"制板机".to_owned()));
}

#[test]
fn missing_inputs_are_not_necessarily_cycles() {
    let recipes = [
        recipe("a", &["x", "x"], &[], &["y"]),
        recipe("b", &["z"], &[], &["z"]),
        recipe("c", &["raw"], &[], &["x", "v"]),
        recipe("d", &["v"], &["absent"], &["w"]),
    ];
    let r = reach(&ids(&["raw"]), &recipes);
    assert_eq!(r.craftable, ["a", "c"]);
    assert_eq!(r.stuck, ["b", "d"]);
    assert_eq!(r.cycles, [["z"]]);
}
