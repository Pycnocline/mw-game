//! 谐质网络的只读状态页：终端、谐罐、端口和自动工作台。管与泵没有页面。

use super::{SitePage, SiteValue};
use mw_mod_magic::{
    kind_key, BenchStage, BenchView, NetView, PortView, StoreView, TankView, BENCH_BLOCK,
    PORT_BLOCKS, STORE_BLOCK, TANK_BLOCKS,
};
use mw_runtime::{BlockPos, World};
use std::borrow::Cow;

type Rows = Vec<(Cow<'static, str>, SiteValue)>;

pub(super) fn is_block(name: &str) -> bool {
    name == STORE_BLOCK
        || name == BENCH_BLOCK
        || PORT_BLOCKS.iter().chain(&TANK_BLOCKS).any(|b| b.0 == name)
}

pub(super) fn describe(sim: &World, [x, y, z]: [i32; 3]) -> Option<SitePage> {
    let pos = BlockPos::new(x, y, z);
    let (_, net) = sim.snapshot::<NetView>()?;
    let (kind, rows) = if let Some(t) = net.terminals.get(&pos) {
        ("essence_terminal", terminal(t))
    } else if let Some(t) = net.tanks.get(&pos) {
        ("essence_tank", tank(t))
    } else if let Some(p) = net.ports.get(&pos) {
        ("essence_port", port(p))
    } else {
        ("essence_bench", bench(net.benches.get(&pos)?))
    };
    Some(SitePage {
        kind: kind.into(),
        rows,
        actions: Vec::new(),
    })
}

/// `刚 4,流 2` 的原始写法，客户端换成谐质名字。
fn essences<K: Copy>(
    list: impl Iterator<Item = (K, u32)>,
    key: impl Fn(K) -> &'static str,
) -> SiteValue {
    let words: Vec<String> = list
        .filter(|(_, n)| *n > 0)
        .map(|(k, n)| format!("{} {n}", key(k)))
        .collect();
    if words.is_empty() {
        SiteValue::Key("empty".into())
    } else {
        SiteValue::Text(words.join(","))
    }
}

fn link(to: Option<BlockPos>) -> SiteValue {
    match to {
        Some(p) => SiteValue::Text(format!("{} {} {}", p.x, p.y, p.z)),
        None => SiteValue::Key("unlinked".into()),
    }
}

fn terminal(t: &StoreView) -> Rows {
    let used: u32 = t.stock.values().sum();
    vec![
        ("cells".into(), SiteValue::Text(t.cells.to_string())),
        (
            "capacity".into(),
            SiteValue::Text(format!("{used} / {}", t.capacity)),
        ),
        (
            "stored".into(),
            essences(t.stock.iter().map(|(k, n)| (*k, *n)), kind_key),
        ),
        (
            "reserved".into(),
            essences(t.reserved.iter().map(|(k, n)| (*k, *n)), kind_key),
        ),
    ]
}

fn tank(t: &TankView) -> Rows {
    let held = essences(t.held.iter().map(|(k, n)| (*k, *n)), kind_key);
    vec![("held".into(), held)]
}

fn port(p: &PortView) -> Rows {
    vec![
        ("link".into(), link(p.link)),
        (
            "buffer".into(),
            essences(p.buffer.iter().map(|(k, n)| (*k, *n)), kind_key),
        ),
    ]
}

fn bench(b: &BenchView) -> Rows {
    let (stage, missing) = match &b.stage {
        BenchStage::Idle => ("bench_idle", None),
        BenchStage::Paused(gap) => ("bench_paused", Some(gap)),
        BenchStage::Ready => ("bench_ready", None),
        BenchStage::Craft => ("bench_craft", None),
    };
    let mut rows: Rows = vec![
        ("link".into(), link(b.link)),
        ("stage".into(), SiteValue::Key(stage.into())),
        ("done".into(), SiteValue::Text(b.done.to_string())),
    ];
    if let Some(gap) = missing.filter(|g| !g.is_empty()) {
        rows.push((
            "missing".into(),
            essences(gap.iter().map(|(k, n)| (*k, *n)), kind_key),
        ));
    }
    rows
}
