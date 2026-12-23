//! 厂房规模曲线：成形检测、改一台设备、改一格外墙、平时每刻各要多久。
//!
//! `cargo run --release -p mw-mod-plant --example hall_scale`，三档内部约 3 万、30 万、400 万格。
//! 世界按坐标现算，不占区块内存，量到的都是厂房自己的开销。

use mw_machine::{FluidIo, Mode, Recipe};
use mw_mod_plant::{Catalog, DeviceSpec, HallIo, Part, PlantSite, PortKind};
use mw_plant_hall::{Capability, HallType};
use mw_plant_line::Res;
use mw_world::coord;
use mw_world::{BlockAccess, BlockId, BlockPos, WorldEvent, AIR};
use std::cell::Cell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

const WALL: BlockId = BlockId(1);
const TERMINAL: BlockId = BlockId(2);
const FILTER: BlockId = BlockId(3);
const IN: BlockId = BlockId(4);
const OUT: BlockId = BlockId(5);
const POWER: BlockId = BlockId(6);
const TOOL: BlockId = BlockId(7);

/// 一种只要求洁净度的厂房和一种设备：每批 1 份料出 8 份，4 秒。
fn catalog() -> Catalog {
    let filter = Part::Provider {
        capability: Capability::Filter(3),
        amount: 75,
        shell: true,
    };
    let parts = [
        (WALL, Part::Wall),
        (TERMINAL, Part::Terminal(0)),
        (FILTER, filter),
        (IN, Part::Port(PortKind::In)),
        (OUT, Part::Port(PortKind::Out)),
        (POWER, Part::Port(PortKind::Power)),
        (TOOL, Part::Device(0)),
    ];
    let mode = Mode {
        duration_ms: 4000,
        power: 2,
    };
    Catalog {
        parts: parts.into_iter().collect(),
        halls: vec![HallType {
            name: "wafer".into(),
            min_cleanliness: 90,
            needs: Vec::new(),
            produces: true,
        }],
        devices: vec![DeviceSpec {
            hall: 0,
            model: "etcher".into(),
            recipe: Recipe {
                id: 1,
                min_tier: 1,
                inputs: vec![(10, 1)],
                outputs: vec![(20, 8)],
                fluids: FluidIo::default(),
                modes: vec![mode],
            },
            graded: true,
            modules: Vec::new(),
        }],
        ..Catalog::default()
    }
}

/// 进料口的料取不完（厂房备够了就不再取），出料口来者不拒。
struct Io;

impl HallIo for Io {
    fn pull(&mut self, _port: BlockPos, max: u64, room: &dyn Fn(Res) -> u64) -> Vec<(Res, u64)> {
        vec![(Res::Item(10), max.min(room(Res::Item(10))))]
    }
    fn takes(&mut self, _port: BlockPos, _res: Res) -> bool {
        true
    }
    fn push(&mut self, _port: BlockPos, _res: Res, n: u64) -> u64 {
        n
    }
}

/// 内部从原点到 `size`（不含）的一整间，四周一层墙。
struct Box3 {
    size: [i32; 3],
    edits: HashMap<BlockPos, BlockId>,
    reads: Cell<u64>,
}

impl BlockAccess for Box3 {
    fn block(&self, p: BlockPos) -> Option<BlockId> {
        self.reads.set(self.reads.get() + 1);
        if let Some(&b) = self.edits.get(&p) {
            return Some(b);
        }
        let [x, y, z] = self.size;
        let edge = [(p.x, x), (p.y, y), (p.z, z)];
        let shell = edge.iter().all(|&(v, n)| v >= -1 && v <= coord(n))
            && edge.iter().any(|&(v, n)| v == -1 || v == coord(n));
        if shell {
            return Some(WALL);
        }
        // 地面上每隔三格一台设备。
        let tool = p.y == 0 && p.x % 3 == 1 && p.z % 3 == 1;
        let inside = edge.iter().all(|&(v, n)| v >= 0 && v < coord(n));
        Some(if tool && inside { TOOL } else { AIR })
    }
}

/// 每刻耗时：总和、最长一刻、刻数。
#[derive(Default)]
struct Ticks {
    total: Duration,
    worst: Duration,
    count: u32,
}

impl Ticks {
    fn add(&mut self, d: Duration) {
        self.total += d;
        self.worst = self.worst.max(d);
        self.count += 1;
    }
    fn show(&self) -> String {
        let ms = |d: Duration| d.as_secs_f64() * 1e3;
        format!(
            "{} 刻，共 {:.1} ms，最长一刻 {:.2} ms",
            self.count,
            ms(self.total),
            ms(self.worst)
        )
    }
}

/// 改一格，再推进到这间厂房检完并重新可用。
fn edit(world: &mut Box3, site: &mut PlantSite, pos: BlockPos, new: BlockId) -> Ticks {
    let old = world.block(pos).unwrap();
    world.edits.insert(pos, new);
    let mut ticks = Ticks::default();
    let t = Instant::now();
    site.on_events(world, &[WorldEvent::BlockChanged { pos, old, new }]);
    let mut first = Some(t.elapsed());
    loop {
        let t = Instant::now();
        site.recheck(world);
        site.run(50, |_| 1 << 40, &mut Io);
        ticks.add(t.elapsed() + first.take().unwrap_or_default());
        let done = site.view(TERM).is_none_or(|v| !v.checking);
        if done {
            return ticks;
        }
    }
}

const TERM: BlockPos = BlockPos::new(0, 0, 0);

fn main() {
    for size in [[50, 12, 50], [100, 30, 100], [250, 64, 250]] {
        let [x, y, z] = size;
        let mut world = Box3 {
            size,
            edits: HashMap::new(),
            reads: Cell::new(0),
        };
        let p = BlockPos::new;
        // 出入口和过滤机组嵌在墙上，铺满半面天花板。
        for (at, b) in [
            (p(-1, 0, 2), IN),
            (p(coord(x), 0, 2), OUT),
            (p(-1, 0, 4), POWER),
        ] {
            world.edits.insert(at, b);
        }
        for i in 0..x * z / 2 {
            world
                .edits
                .insert(p(coord(i % x), coord(y), coord(i / x)), FILTER);
        }
        let mut site = PlantSite::new(catalog());
        println!("内部 {x}×{y}×{z}，{} 格", x * y * z);
        let built = edit(&mut world, &mut site, TERM, TERMINAL);
        let view = site.view(TERM).unwrap();
        assert!(view.formed, "{view:?}");
        println!("  首次成形（{} 台设备）：{}", view.devices, built.show());
        let tool = edit(&mut world, &mut site, p(2, 0, 2), TOOL);
        println!("  加一台设备：{}", tool.show());
        let shell = edit(&mut world, &mut site, p(-1, 1, 1), FILTER);
        println!("  墙上换成过滤机组：{}", shell.show());
        let hole = edit(&mut world, &mut site, p(-1, 1, 1), AIR);
        println!("  打一个洞：{}", hole.show());
        let fixed = edit(&mut world, &mut site, p(-1, 1, 1), WALL);
        println!("  补上洞：{}", fixed.show());
        let mut calm = Ticks::default();
        for _ in 0..2_000 {
            let t = Instant::now();
            site.recheck(&world);
            site.run(50, |_| 1 << 40, &mut Io);
            calm.add(t.elapsed());
        }
        println!(
            "  平时：{}，{:?}",
            calm.show(),
            site.view(TERM).unwrap().stall
        );
    }
}
