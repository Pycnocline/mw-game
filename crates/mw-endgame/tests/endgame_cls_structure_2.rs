//! 终局结构件（二）玩法验收：读分片、驱动公开接口。期望值由登记册说明列与设计篇手工推导。

use mw_endgame::archive::{Atlas, Collector, Material};
use mw_endgame::endgame_cls_structure_2::{dense, vault};
use mw_endgame::vault_tower::{Eta, Tower};
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");
const GROUP: &str = "endgame-cls-structure-2";

fn shard() -> Value {
    let p = format!("{ROOT}/shards/{GROUP}/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap()
        .clone()
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan[GROUP]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(have, want);
    assert_eq!(want.len(), 41);
    for n in 1..=8 {
        assert!(want.contains(&vault::layer_id(n).unwrap()));
    }
    for t in 3..=7 {
        assert!(want.contains(&vault::port_id(t).unwrap()));
    }
    assert_eq!(vault::layer_id(9), None);
    assert_eq!(vault::port_id(2), None);
    let prov: Vec<String> = shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["provisional"] == true)
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        prov,
        ["base:catalyst_drain_valve", "base:dense_core_unsealer"]
    );
}

#[test]
fn tower_layers_stabilizers_and_ports() {
    assert_eq!(vault::layers_from_placed(&[1, 2, 3]), Some(3));
    assert_eq!(vault::layers_from_placed(&[1, 3]), None);
    assert_eq!(vault::layers_from_placed(&[]), None);
    for n in 1..=8u8 {
        let cap = entry(&vault::layer_id(n).unwrap())["fields"]["capacity_units"]
            .as_u64()
            .unwrap();
        assert_eq!(cap, 1_000_000_000 * 4u64.pow(n as u32 - 1));
        assert_eq!(Tower::new(n, 0).capacity(), cap);
    }
    // 缺一个稳定器：塔停止输入输出，存量不丢，并提示缺失坐标。
    let mut t = Tower::new(1, 700);
    let present = [[11, 5, 10], [9, 5, 10], [10, 5, 11]];
    vault::apply_stabilizers(&mut t, [10, 5, 10], &present);
    assert_eq!(t.missing, vec![[10, 5, 9]]);
    assert!(!t.active());
    let flow = t.step(1_000, 100, 0);
    assert_eq!((flow.accepted_in, t.stored_units()), (0, 700));
    vault::apply_stabilizers(
        &mut t,
        [10, 5, 10],
        &[present[0], present[1], present[2], [10, 5, 9]],
    );
    assert!(t.active());
}

#[test]
fn ports_cap_the_rates_and_the_panel_reads_them_back() {
    use vault::{Dir, Port};
    let ports = [
        Port {
            dir: Dir::Input,
            tier: 3,
            cap_per_s: 1_000,
        },
        Port {
            dir: Dir::Input,
            tier: 4,
            cap_per_s: 1_500,
        },
        Port {
            dir: Dir::Output,
            tier: 3,
            cap_per_s: 400,
        },
    ];
    assert_eq!(vault::through_ports(&ports, 5_000, 900), (2_500, 400));
    assert_eq!(vault::through_ports(&ports, 100, 100), (100, 100));
    let mut t = Tower::new(1, 0);
    let (input, demand) = vault::through_ports(&ports, 5_000, 900);
    t.step(60_000, input, demand);
    // 净流入 2,500 − 400 = 2,100 单位/秒，60 秒共 126,000。
    let v = vault::panel(&t, input, demand);
    assert_eq!((v.stored, v.net_60s), (126_000, 126_000));
    assert_eq!(v.capacity, 1_000_000_000);
    // 距充满：(1,000,000,000 − 126,000) ÷ 2,100 向上取整，毫秒制。
    assert_eq!(
        v.eta,
        Eta::FullIn((1_000_000_000_000u64 - 126_000_000).div_ceil(2_100))
    );
}

fn mats() -> Vec<Material> {
    vec![
        Material {
            key: 1,
            target: 10_000,
            family: 0,
        },
        Material {
            key: 2,
            target: 8_000,
            family: 0,
        },
        Material {
            key: 3,
            target: 2_000,
            family: 1,
        },
    ]
}

#[test]
fn atlas_terminal_and_unsealer() {
    let m = mats();
    let mut atlas = Atlas::new(vec![0, 1]);
    atlas.add(0);
    let rows = dense::terminal(&atlas, &m);
    assert_eq!(rows.len(), 2);
    assert!(rows[0].lit && rows[0].need.is_empty());
    assert!(!rows[1].lit);
    assert_eq!(rows[1].need, vec![(3, 2_000)]);
    // 解封返还目标数量的 50%，图鉴不变。
    assert_eq!(dense::unseal_refund(&m[0]), 5_000);
    assert_eq!(dense::unseal_refund(&m[2]), 1_000);
    assert!(atlas.lit(0));
    assert_eq!(
        entry("base:dense_core_unsealer")["fields"]["refund_percent_of_target"],
        50
    );
}

#[test]
fn particle_array_parallel_equals_cells_and_pauses_without_power() {
    let blocks = [
        "base:particle_array_controller",
        "base:particle_array_cell",
        "base:particle_array_cell",
        "base:particle_array_cell",
        "base:particle_array_shell",
    ];
    let cells = dense::assemble_array(&blocks).unwrap();
    assert_eq!(cells, 3);
    assert_eq!(
        dense::assemble_array(&blocks[1..]),
        Err(dense::ArrayError::Controller)
    );
    assert_eq!(
        dense::assemble_array(&blocks[..1]),
        Err(dense::ArrayError::NoCells)
    );
    let mut c = Collector::new(cells);
    // 3 个单元：300 秒 ÷ 3 = 100 秒一份；断电的 50 秒不计。
    assert_eq!(c.advance(99_999, true), 0);
    assert_eq!(c.advance(50_000, false), 0);
    assert_eq!(c.advance(1, true), 1);
    let mut one = Collector::new(1);
    assert_eq!(one.advance(299_999, true), 0);
    assert_eq!(one.advance(1, true), 1);
}
