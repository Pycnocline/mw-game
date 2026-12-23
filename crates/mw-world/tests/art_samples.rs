//! 交给美术的样例文件（docs/design/art/samples）要一直能被读进来。

#[test]
fn multiblock_sample_parses() {
    let text = include_str!("../../../docs/design/art/samples/multiblock/pump_house.txt");
    let cells = mw_world::boxlist::parse(text).expect("样例应能解析");
    let has = |key: &str| cells.iter().any(|c| c.key == key);
    assert!(has("接口:进水") && has("接口:出水") && has("控制器"));
    // 行尾的 m 把外墙放到西边。
    assert!(cells.iter().any(|c| c.key == "外墙" && c.at[0] < 0));
}
