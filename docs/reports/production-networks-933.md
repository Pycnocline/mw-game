# 十万台机器共网的单线程基线与小图校验

配套 [#933 设计草案](../design/simulation/production-networks.md)。基准提交 `509074bd34c85a32d05bfc398b21df3963a017b02c7799cea87d7fcd9fdc8367`，Linux x86-64，工具链 1.85.1，主机可见 14 个逻辑处理器。两项实验都用单线程优化构建。附录给出本次运行的完整探针。

## 现有路径会重复做多少次工作

把同一秒切成 20 段，[现有工厂](../../crates/mw-machine/src/plant.rs)每次进入和到达终点都会配电。没有中途事件时共调用 40 次。只给一次终点就调用 2 次。两种运行均实际执行了配电、开工、推进、完工和下一批开工。比较的是调用频率的代价，尚未跨过多个生产周期，也没有启用并行算法。

| 电源上限 | 调用间隔 ms | 配电次数 | 总耗时中位数 ms | 其中分配器中位数 ms | 完成批数 | 继续加工台数 |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 2,000,000 | 50 | 40 | 4,371.407 | 560.404 | 100,000 | 100,000 |
| 2,000,000 | 1,000 | 2 | 257.479 | 31.348 | 100,000 | 100,000 |
| 1,500,000 | 50 | 40 | 3,903.013 | 487.560 | 75,000 | 75,000 |
| 1,500,000 | 1,000 | 2 | 214.404 | 24.688 | 75,000 | 75,000 |

同供电条件下两种调用间隔的总耗时中位数之比分别为 **16.98×、18.20×**。满供的 50 ms 组中，分配器耗时中位数约占总耗时中位数的 13%。因此还要测请求生成、索引、逐台更新和复制。仅凭这组计时无法把其余开销归因到某一处。

- 使用抽象电网，101 个节点，中心是一个 7 级燃料电源，端口宽 100，初始燃料 150,000,000,000。100 根容量 81,000 的独立电缆各带 1,000 台机器。无储能、物流、地形或网络同步。没有为十万台设备各建一条世界方块线路。
- 机器按编号顺序分配，无共享负载端口。每台一槽、原料 120、输入输出容量各 200、订单 60 批。每批耗料 2、产出 1、功率 20（每毫秒消耗 20 毫单位能源）、耗时 1,000 游戏毫秒。满供全开，限供按现有顺序让前 75,000 台开工。每条满载支路仅用 20,000。
- 每档三轮，每次重新建厂，无单独预热。每轮两种间隔的先后顺序交替。计时只包围 `advance_to` 循环，含计时探针，排除建厂和比对。分配器计时仅包围 `FlowAllocator.allocate`，不含输入构造。分别取两列中位数。三轮不能用来估算尾延迟。
- 每轮只在 1,000 ms 比对时钟、燃料、整个分配结果和十万份机器状态。另逐台检验工作机剩料 116、产物 1、能耗 20,000、在制 1，未获电机器剩料 120、其余三项为 0。第二批在终点已扣料，燃料只消耗第一秒的用量。六对均通过。中间状态、长期跳算和端到端开服性能仍待验证。

[此前的混合负载](bench-792.md)同时生成地形，独立产线测试则使用多个世界。两者均不能与本表相除来估算共网多核加速。

## 等功率星形图的独立校验

逐项计算草案中的排名公式，与 [默认分配器](../../crates/mw-power/src/alloc.rs)比对。两条支路容量各取 1 至 3 份，单个电源上限取 0 至 6 份，每份 20。对长度 1 至 6 的请求枚举全部左右支路排列。`3 × 3 × 7 × (2 + 4 + 8 + 16 + 32 + 64) = 7,938` 例均一致，覆盖每项批准量、等待原因、两条线路占用和电源输出。这里只验证串行公式，分页并行、更多支路、跨时刻复用和一般拓扑须另测。

## 复现

在含基准提交的仓库根目录运行。以下命令将两个探针提取到临时目录，只在基准提交的副本编译。第一项逐行输出电源上限、调用间隔、配电次数、总微秒和分配器微秒，第二项输出通过的组合数。计时受机器与后台负载影响。

```sh
set -eu
src=$(mktemp -d)
git archive 509074bd34c85a32d05bfc398b21df3963a017b02c7799cea87d7fcd9fdc8367 | tar -xf - -C "$src"
python3 - "$src" <<'PY'
import re, sys
from pathlib import Path
target = Path(sys.argv[1]) / "crates/mw-machine/examples"
target.mkdir(exist_ok=True)
doc = Path("docs/reports/production-networks-933.md").read_text(encoding="utf-8")
blocks = re.findall(r"(?ms)^```rust\n(.*?)^```$", doc)
assert len(blocks) == 2
for name, code in zip(("grid933", "ranks933"), blocks):
    (target / (name + ".rs")).write_text(code, encoding="utf-8")
PY
cd "$src"
cargo run --locked --release -p mw-machine --example grid933
cargo run --locked --release -p mw-machine --example ranks933
```

<details>
<summary>单线程计时与状态核对</summary>

```rust
//! 仅测 Plant 的现有推进路径。耗时以微秒输出。
use mw_machine::{Inventory, Machine, MachineView, Mode, Plant, Recipe};
use mw_power::*;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

static CALLS: AtomicU64 = AtomicU64::new(0);
static NS: AtomicU64 = AtomicU64::new(0);
struct Timed;
impl Allocator for Timed {
    fn allocate(&self, input: &AllocInput) -> Allocation {
        let t = Instant::now();
        let result = FlowAllocator.allocate(input);
        NS.fetch_add(t.elapsed().as_nanos() as u64, Relaxed);
        CALLS.fetch_add(1, Relaxed);
        result
    }
}

fn run(supply: u64, step: u64) -> Plant {
    let source = Source {
        port: Port { node: 0, tier: 7, width: 100, seq: 0 },
        priority: 0, max_output: supply, kind: SourceKind::Fuel,
    };
    let links = (1..=100).map(|b| Link {
        a: 0, b, capacity: 81_000, kind: LinkKind::Cable { rated_tier: 7 },
    }).collect();
    let mut grid = Grid::new(GridSpec { nodes: 101, links, sources: vec![source], stores: vec![] });
    grid.add_fuel(0, 150_000_000_000);
    let mut plant = Plant::new(grid, Box::new(Timed));
    let recipe = Recipe {
        id: 1, min_tier: 1, inputs: vec![(1, 2)], outputs: vec![(2, 1)],
        fluids: Default::default(), modes: vec![Mode { duration_ms: 1000, power: 20 }],
    };
    for id in 0..100_000 {
        let port = Port { node: 1 + id / 1000, tier: 7, width: 1, seq: id as u32 + 1 };
        let mut m = Machine::new(7, 1, port, Inventory::new(200), Inventory::new(200));
        m.input.insert(1, 120);
        m.set_order(recipe.clone(), 60, 0).unwrap();
        plant.add_machine(m);
    }
    CALLS.store(0, Relaxed);
    NS.store(0, Relaxed);
    let t = Instant::now();
    for i in 1..=1000 / step {
        plant.advance_to(i * step).unwrap();
    }
    let us = t.elapsed().as_micros();
    println!("{} {} {} {} {}", supply, step, CALLS.load(Relaxed), us, NS.load(Relaxed) / 1000);
    plant
}

fn main() {
    for supply in [2_000_000, 1_500_000] {
        for first in [50, 1000, 50] {
            let a = run(supply, first);
            let b = run(supply, 50_000 / first);
            assert_eq!(a.flows(), b.flows());
            for p in [&a, &b] {
                assert_eq!(p.now_ms(), 1000);
                assert_eq!(p.grid().fuel(0), 150_000_000_000 - supply * 1000);
            }
            for i in 0..100_000 {
                let m = a.machine(i);
                assert!(*m == *b.machine(i));
                let n = u32::from((i as u64) < supply / 20);
                assert_eq!((m.input.count(1), m.output.count(2)), (120 - 4 * n, n));
                assert_eq!(m.energy_used(), u64::from(n) * 20_000);
                assert_eq!(m.batches().len(), n as usize);
            }
        }
    }
}
```

</details>

<details>
<summary>两条支路的穷举比对</summary>

```rust
//! 检查等功率、两支路星形图的排名公式。主干分配器提供对照。
use mw_power::*;
fn main() {
    let mut cases = 0;
    let port = |node, seq| Port { node, tier: 7, width: 1, seq };
    for (left, right) in (1..=3).flat_map(|a| (1..=3).map(move |b| (a, b))) {
        let limits = [left, right];
        for power in 0..=6 {
            let source = Source {
                port: port(0, 0), priority: 0, kind: SourceKind::Fuel, max_output: power * 20,
            };
            let links = (0..2).map(|b| Link {
                a: 0, b: b + 1, capacity: limits[b] * 20, kind: LinkKind::Cable { rated_tier: 7 },
            }).collect();
            let mut grid = Grid::new(GridSpec { nodes: 3, links, sources: vec![source], stores: vec![] });
            grid.add_fuel(0, 100_000);
            for len in 1..=6 {
                for mask in 0_usize..1 << len {
                    let loads: Vec<_> = (0..len).map(|id| LoadReq {
                        id, port: port(1 + ((mask >> id) & 1), id as u32 + 1), min_tier: 1, demand: 20,
                    }).collect();
                    let actual = grid.dispatch(&loads);
                    let mut rank = [0, 0];
                    let mut used = [0, 0];
                    let mut before = 0;
                    for req in loads {
                        let b = req.port.node - 1;
                        let fits = rank[b] < limits[b];
                        let (granted, wait) = if before >= power {
                            (0, Wait::SourceShort)
                        } else if !fits {
                            (0, Wait::Link(b))
                        } else {
                            (20, Wait::None)
                        };
                        rank[b] += 1;
                        before += u64::from(fits);
                        used[b] += granted;
                        assert_eq!(actual.loads[req.id], LoadResult { id: req.id, granted, wait });
                    }
                    assert_eq!(actual.link_used, used);
                    assert_eq!(actual.source_out, [used[0] + used[1]]);
                    cases += 1;
                }
            }
        }
    }
    println!("cases={cases}");
}
```

</details>
