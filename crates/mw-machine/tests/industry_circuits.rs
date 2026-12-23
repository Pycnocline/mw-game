//! Group `industry-circuits`: the shard lists exactly the planned ids. The expected
//! count comes from the design table, not from the shard.

use serde_json::Value;
use std::collections::BTreeSet;

const GROUP: &str = "industry-circuits";

fn read(rel: &str) -> Value {
    let path = format!("{}/../mw-content/data/{rel}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn shard_ids_equal_plan() {
    let want: BTreeSet<String> = read("shard-plan.json")[GROUP]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let shard = read(&format!("shards/{GROUP}/shard.json"));
    assert_eq!(shard["group"], GROUP);
    let list: Vec<String> = shard["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = list.iter().cloned().collect();
    assert_eq!(list.len(), have.len());
    assert_eq!(have, want);
    // 16 条原有条目（含过滤器、晶片、芯片、壁板与门）加 28 个厂房方块，减去 4 个旧控制器、五代晶片和芯片各 1 个后为 42。
    // 芯片工序再加 15 个方块、11 种物品。
    // 再加炼化厂的终端和六种设备，电池厂的终端、八台设备和十种物品。
    // 炼化支线的三种设备。汽车厂的终端、十台设备和四种车身件。
    // 三种共用柜子，大型钢铁厂的两样中间料。
    // 铝厂的终端、七种工位和四种中间品。玻璃厂的终端、九台设备和七种物品。
    // 造船厂的终端、七种工位和四种船体件。
    // 电池厂的烘干段和湿极卷。炼化用的加热炉、冷凝器、泵组。
    // 港口的调度台和岸桥。
    // 电路板厂的终端、十台设备和七种在制板。
    assert_eq!(
        want.len(),
        42 + 15 + 11 + 7 + 19 + 3 + 15 + 3 + 2 + 12 + 17 + 12 + 2 + 3 + 2 + 18
    );
}
