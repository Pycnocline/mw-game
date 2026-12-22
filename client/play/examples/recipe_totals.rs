//! 配方总账：物品与流体按最省的配方链展开到原料，给出原料总量、各工位单机工时与耗电，
//! 并报出增殖回路，以及既没有配方、也不是地形方块掉落的原料。
//! cd client && cargo run --locked --release -p mw-play --features factory --example recipe_totals [行数] [键…]
#[cfg(feature = "factory")]
mod totals {
    use mw_items::{ItemRegistry, Kind};
    use mw_world::{BlockId, BlockRegistry, Registry};
    use mw_worldgen::Palette;
    use std::collections::{BTreeMap, BTreeSet};

    /// 一条做法。数量单位：物品按件，流体按升。
    struct Way {
        station: String,
        out: f64,
        inputs: Vec<(usize, f64)>,
        time_ms: f64,
        energy: f64,
    }

    #[derive(Default)]
    struct Bill {
        raw: BTreeMap<usize, f64>,
        busy_ms: BTreeMap<String, f64>,
        energy: f64,
    }

    struct Book {
        /// 节点名：物品键在前，流体记作 `fluid:键`。
        names: Vec<String>,
        ways: Vec<Vec<Way>>,
        /// 拆世界地形方块能拿到的物品，一律按原料计。
        world: BTreeSet<usize>,
    }

    fn world_drops(items: &ItemRegistry) -> BTreeSet<usize> {
        let mut blocks = Registry::new();
        Palette::register(&mut blocks).expect("地形方块应能登记");
        (0..blocks.len())
            .filter_map(|i| blocks.def(BlockId(i as _)))
            .filter_map(|d| mw_sandbox::mapping::drop_for_block(items, &d.name))
            .filter_map(|key| items.id(&key).map(|i| i.0 as usize))
            .collect()
    }

    impl Book {
        fn node(&mut self, name: String) -> usize {
            self.names
                .iter()
                .position(|n| *n == name)
                .unwrap_or_else(|| {
                    self.names.push(name);
                    self.ways.push(Vec::new());
                    self.names.len() - 1
                })
        }

        fn load() -> Self {
            let (items, recipes) = mw_play::default_items().expect("物品与配方表应能装配");
            let mut book = Book {
                names: items.ids().map(|i| items.get(i).key.clone()).collect(),
                ways: items.ids().map(|_| Vec::new()).collect(),
                world: world_drops(&items),
            };
            for r in recipes.all() {
                let (time_ms, energy) = match &r.kind {
                    Kind::Process {
                        time_ms, energy, ..
                    } => (*time_ms, *energy),
                    _ => (0, 0),
                };
                book.ways[r.output.item.0 as usize].push(Way {
                    station: r.station.clone(),
                    out: f64::from(r.output.count),
                    inputs: r
                        .ingredients()
                        .iter()
                        .map(|s| (s.item.0 as usize, f64::from(s.count)))
                        .collect(),
                    time_ms: time_ms.into(),
                    energy: energy.into(),
                });
            }
            let stations = mw_play::station_book().expect("流体配方应能读取");
            for f in stations.fluids() {
                let mut inputs = Vec::new();
                for (key, n) in &f.items_in {
                    inputs.push((book.node(key.clone()), f64::from(*n)));
                }
                for (key, ml) in &f.fluids_in {
                    inputs.push((book.node(format!("fluid:{key}")), f64::from(*ml) / 1000.0));
                }
                let fluids = f
                    .fluids_out
                    .iter()
                    .map(|(k, ml)| (format!("fluid:{k}"), f64::from(*ml) / 1000.0));
                let solids = f.items_out.iter().map(|(k, n)| (k.clone(), f64::from(*n)));
                for (name, out) in fluids.chain(solids).collect::<Vec<_>>() {
                    let at = book.node(name);
                    book.ways[at].push(Way {
                        station: f.station.clone(),
                        out,
                        inputs: inputs.clone(),
                        time_ms: f.time_ms.into(),
                        energy: f.energy.into(),
                    });
                }
            }
            book
        }

        fn is_raw(&self, node: usize) -> bool {
            self.ways[node].is_empty() || self.world.contains(&node)
        }

        /// 反复松弛求每个节点的最省做法，原料记 1 份。
        /// 来源不明的原料比较时记很贵，免得盖过世界里拿得到的做法。
        /// 轮数用尽仍在变便宜的节点处在增殖回路上。
        fn cheapest(&self) -> (Vec<Option<usize>>, BTreeSet<usize>) {
            let mut cost: Vec<f64> = (0..self.ways.len())
                .map(|n| match () {
                    _ if self.world.contains(&n) => 1.0,
                    _ if self.is_raw(n) && self.names[n].starts_with("fluid:") => 1.0,
                    _ if self.is_raw(n) => 1e6,
                    _ => f64::INFINITY,
                })
                .collect();
            let mut pick = vec![None; self.ways.len()];
            let mut moving = BTreeSet::new();
            for round in 0..400 {
                moving.clear();
                for (node, ways) in self
                    .ways
                    .iter()
                    .enumerate()
                    .filter(|(n, _)| !self.world.contains(n))
                    .filter(|(n, _)| !self.world.contains(n))
                {
                    for (i, w) in ways.iter().enumerate() {
                        let c = w.inputs.iter().map(|&(k, n)| cost[k] * n).sum::<f64>() / w.out;
                        if c < cost[node] * (1.0 - 1e-9) {
                            cost[node] = c;
                            // 后段只用来找回路，做法沿用前段选定的。
                            if round < 40 {
                                pick[node] = Some(i);
                            }
                            moving.insert(node);
                        }
                    }
                }
                if moving.is_empty() {
                    break;
                }
            }
            (pick, moving)
        }

        fn expand(
            &self,
            node: usize,
            count: f64,
            pick: &[Option<usize>],
            path: &mut Vec<usize>,
            bill: &mut Bill,
        ) {
            let way = pick[node].map(|i| &self.ways[node][i]);
            let Some(w) = way.filter(|_| !path.contains(&node)) else {
                *bill.raw.entry(node).or_default() += count;
                return;
            };
            let batches = count / w.out;
            *bill.busy_ms.entry(w.station.clone()).or_default() += batches * w.time_ms;
            bill.energy += batches * w.energy;
            path.push(node);
            for &(k, n) in &w.inputs {
                self.expand(k, batches * n, pick, path, bill);
            }
            path.pop();
        }
    }

    impl Book {
        /// 单个节点的做法、去向，以及出 1 份时各工位的机器配比（以最忙工位记 1 的相对台数）。
        fn detail(&self, name: &str, pick: &[Option<usize>]) {
            let Some(at) = self.names.iter().position(|n| n == name) else {
                println!("没有 {name}");
                return;
            };
            for w in &self.ways[at] {
                let need: Vec<_> = w
                    .inputs
                    .iter()
                    .map(|&(k, n)| format!("{}×{n}", self.names[k]))
                    .collect();
                println!(
                    "做法 {name}×{} = {} @{}",
                    w.out,
                    need.join(" + "),
                    w.station
                );
            }
            for (out, ways) in self.ways.iter().enumerate() {
                for w in ways
                    .iter()
                    .filter(|w| w.inputs.iter().any(|&(k, _)| k == at))
                {
                    println!("用途 {name} -> {} @{}", self.names[out], w.station);
                }
            }
            let mut bill = Bill::default();
            self.expand(at, 1.0, pick, &mut Vec::new(), &mut bill);
            let top = bill.busy_ms.values().copied().fold(0.0, f64::max);
            for (station, ms) in bill.busy_ms.iter().filter(|_| top > 0.0) {
                println!(
                    "配比 {name} {station} {:.2}（单机 {:.0} 秒）",
                    ms / top,
                    ms / 1000.0
                );
            }
        }
    }

    pub fn run() {
        let book = Book::load();
        let (pick, loops) = book.cheapest();
        let mut args = std::env::args().skip(1);
        let rows = args.next().and_then(|a| a.parse().ok()).unwrap_or(40);
        let wanted: Vec<_> = args.collect();
        println!("增殖回路节点 {}：", loops.len());
        for &n in loops.iter().take(30) {
            println!("  {}", book.names[n]);
        }
        for name in &wanted {
            book.detail(name, &pick);
        }
        let mut table: Vec<_> = (0..book.ways.len())
            .filter(|&n| !book.ways[n].is_empty())
            .map(|n| {
                let mut bill = Bill::default();
                book.expand(n, 1.0, &pick, &mut Vec::new(), &mut bill);
                (bill.raw.values().sum::<f64>(), n, bill)
            })
            .collect();
        table.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        println!(
            "物品\t原料总量\t能量\t单机总工时秒\t最忙工位\t最忙工位秒\t主要原料\t查不到来源的原料"
        );
        for (i, (raw, node, bill)) in table.iter().enumerate() {
            let name = &book.names[*node];
            if i >= rows && !wanted.iter().any(|w| w == name) {
                continue;
            }
            let total: f64 = bill.busy_ms.values().sum();
            let top = bill.busy_ms.iter().max_by(|a, b| a.1.total_cmp(b.1));
            let (station, ms) = top.map_or(("-", 0.0), |(s, ms)| (s.as_str(), *ms));
            let most = bill.raw.iter().max_by(|a, b| a.1.total_cmp(b.1));
            let most = most.map_or(String::new(), |(n, c)| format!("{}×{c:.0}", book.names[*n]));
            let unknown: Vec<_> = bill
                .raw
                .keys()
                .filter(|n| !book.world.contains(n) && !book.names[**n].starts_with("fluid:"))
                .map(|&n| book.names[n].as_str())
                .collect();
            let unknown = unknown.join(",");
            println!(
                "{name}\t{raw:.0}\t{:.0}\t{:.0}\t{station}\t{:.0}\t{most}\t{unknown}",
                bill.energy,
                total / 1000.0,
                ms / 1000.0
            );
        }
    }
}

fn main() {
    #[cfg(feature = "factory")]
    totals::run();
}
