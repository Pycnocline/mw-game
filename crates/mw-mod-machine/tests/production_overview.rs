//! Compare the wired machine dashboard and save domains with event settlement.
//! The fixture supplies physical power. All machine commands go through the world.

use mw_machine::Plant;
use mw_mod_machine::{
    AllocStrategy, MachineModule, MachineSnapshot, MachineSystem, RecipeSpec, MACHINE_ID,
};
use mw_power::{Grid, GridSpec, Link, LinkKind, PageExecutor, Port, Source, SourceKind};
use mw_runtime::{
    BuildError, Builder, Context, MemoryStore, Module, ModuleSet, RawCmd, System, Wake, World,
    WorldConfig,
};
use mw_world::{coord, BlockPos};
use std::collections::BTreeMap;
use std::sync::Arc;

const COUNT: usize = 35;
const SUPPLY: &str = "base:test_supply";

// Installation order controls priority. Positions control display order.
fn position(id: usize) -> BlockPos {
    BlockPos::new(coord(((id * 11 + 7) % COUNT) as i32), 0, 0)
}

struct Supply;

impl Module for Supply {
    fn id(&self) -> &'static str {
        SUPPLY
    }
    fn build(&self, builder: &mut Builder) -> Result<(), BuildError> {
        builder.system(Self)
    }
}

impl System for Supply {
    type Snapshot = ();
    fn name(&self) -> &'static str {
        SUPPLY
    }
    fn tick(&mut self, _: &mut Context<'_>) -> Wake {
        Wake::EveryTick
    }
    fn snapshot(&self) {}
    fn save(&self) -> Vec<u8> {
        vec![]
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Ok(Self)
    }
}

fn grid(powered: usize) -> Grid {
    let watts = 20 * powered as u64;
    let mut grid = Grid::new(GridSpec {
        nodes: COUNT + 1,
        links: (1..=COUNT)
            .map(|b| Link {
                a: 0,
                b,
                kind: LinkKind::Cable { rated_tier: 1 },
                capacity: 20,
            })
            .collect(),
        sources: vec![Source {
            port: Port {
                node: 0,
                tier: 1,
                width: 255,
                seq: 1,
            },
            kind: SourceKind::Free,
            priority: 0,
            max_output: watts,
        }],
        stores: vec![],
    });
    grid.set_free_output(0, watts);
    grid
}

struct Reverse;

impl PageExecutor for Reverse {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        page_size: usize,
        f: F,
    ) {
        for (index, page) in data.chunks_mut(page_size).enumerate().rev() {
            f(index * page_size, page);
        }
    }
}

fn world(powered: usize, paged: bool, extra: bool) -> World {
    let recipe = RecipeSpec {
        id: 1,
        name: "base:part".into(),
        min_tier: 1,
        inputs: vec![(1, 2)],
        outputs: vec![(2, 1)],
        duration_ms: 100,
        power: 20,
    };
    let mut set = ModuleSet::new();
    set.add(Supply)
        .add(MachineModule::new(AllocStrategy::Flow, vec![recipe]).wired());
    let nodes: Arc<BTreeMap<_, _>> =
        Arc::new((0..COUNT).map(|id| (position(id), id + 1)).collect());
    set.coordinate_with_pool::<MachineSystem, Supply>(
        MACHINE_ID,
        SUPPLY,
        move |machines, _, now, _| {
            let run = |plant: &mut Plant| {
                let previous = std::mem::replace(plant.grid_mut(), grid(powered));
                if !paged {
                    plant.advance_to(now).unwrap();
                    *plant.grid_mut() = previous;
                    assert!(plant.production_overview().is_none());
                    return;
                }
                let split = plant.now_ms() + 17;
                let first = plant.advance_parallel(split, &Reverse, 8).unwrap();
                let second = plant.advance_parallel(now, &Reverse, 5).unwrap();
                assert_eq!(first.star_solves, 1);
                assert_eq!(second.dense_steps, 1);
                // Return the physical grid before the actual panel reads the snapshot.
                *plant.grid_mut() = previous;
                let overview = plant.production_overview();
                if extra {
                    assert!(overview.is_none());
                } else {
                    let view = overview.expect("wired dashboard must have a complete dense view");
                    assert_eq!(view.rows.len(), COUNT);
                    assert_eq!(view.running, powered);
                    assert_eq!(view.progress_ms, now % 100);
                }
            };
            if paged {
                assert_eq!(machines.shared_terminals().len(), COUNT);
                machines.settle_shared_circuit(now, &nodes, run);
            } else {
                machines.settle_circuit(now, &nodes, run);
            }
            (true, false)
        },
    );
    set.build(WorldConfig {
        tick_ms: 250,
        ..Default::default()
    })
    .unwrap()
}

fn install(world: &mut World, extra: bool) {
    let mut op = 0;
    let mut send = |command: String| {
        op += 1;
        world
            .submit(RawCmd {
                target: MACHINE_ID.into(),
                player: 1,
                op,
                expected_revision: world.revision(MACHINE_ID).unwrap(),
                payload: command.into_bytes(),
            })
            .unwrap();
    };
    for id in 0..COUNT {
        let x = position(id).x;
        send(format!("place_machine {x} 0 0 1 1 64"));
        send(format!("insert {x} 0 0 1 {}", 30 + id));
        send(format!("order {x} 0 0 1 12"));
    }
    if extra {
        // A denied machine with unrelated stock must force a complete inventory read.
        send(format!("insert {} 0 0 3 7", position(COUNT - 1).x));
    }
}

fn check(view: &MachineSnapshot, now: u64, powered: usize, extra: bool) {
    let watts = powered as u64 * 20;
    assert_eq!(view.now_ms, now);
    assert_eq!(view.power_available, watts);
    assert_eq!(view.power_granted, watts);
    assert_eq!(view.total_energy, watts * now);
    assert_eq!(view.machines.len(), COUNT);
    for id in 0..COUNT {
        let pos = position(id);
        let m = &view.machines[pos.x as usize];
        let on = id < powered;
        let done = u64::from(on) * (now / 100);
        let started = done + u64::from(on);
        let stock = 30 + id as u64 + 7 * u64::from(extra && id == COUNT - 1);
        assert_eq!(m.pos, pos);
        assert_eq!(m.input_total, stock - 2 * started);
        assert_eq!(m.output_total, done);
        assert_eq!(m.remaining_batches, 12 - started);
        assert_eq!(m.running_batches, usize::from(on));
        assert_eq!(m.progress_ms, on.then_some(now % 100));
        assert_eq!(m.energy_used, u64::from(on) * now * 20);
        assert_eq!(m.wait, if on { "none" } else { "source_short" });
        assert_eq!(m.blocked, None);
        assert_eq!(m.eta_ms, None);
    }
}

#[test]
fn wired_dashboards_and_saves_match_at_full_and_partial_power() {
    for (powered, extra) in [(COUNT, false), (17, false), (17, true)] {
        let mut reference = world(powered, false, extra);
        let mut paged = world(powered, true, extra);
        install(&mut reference, extra);
        install(&mut paged, extra);
        for now in [250, 500, 750] {
            reference.step().unwrap();
            paged.step().unwrap();
            let actual = paged.snapshot::<MachineSnapshot>().unwrap();
            assert_eq!(Some(actual), reference.snapshot::<MachineSnapshot>());
            check(actual.1, now, powered, extra);
            let mut old = MemoryStore::default();
            let mut new = MemoryStore::default();
            reference.save(&mut old).unwrap();
            paged.save(&mut new).unwrap();
            assert_eq!(new, old);
            if now == 250 {
                paged = world(powered, true, extra);
                paged.load(&mut new).unwrap();
            }
        }
    }
}
