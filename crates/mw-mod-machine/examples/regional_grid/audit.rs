//! 核账不计入耗时。复原镜像，逐行校验，再核对库存、在途、总电耗和线路。
use crate::world::{duration, World, COUNT, STOCK, WATTS};
use mw_machine::{ProductionMirror, ProductionRow};
use mw_mod_machine::Workshop;
use mw_runtime::SimPool;

fn mix(hash: &mut u64, value: u64) {
    *hash = (*hash ^ value).wrapping_mul(0x100000001b3);
}

pub fn check(
    world: &World,
    pool: Option<&SimPool>,
    rows: &mut Vec<ProductionRow>,
    mirror: Option<&ProductionMirror>,
    hash: &mut u64,
    final_frame: bool,
) {
    let shop = &world.shop;
    let plant = &shop.factory.plant;
    if let Some(m) = mirror {
        m.materialize(&Workshop::production_pages(pool), rows);
        let mut full = Vec::new();
        shop.read_production_into(1, world.output, pool, &mut full);
        assert_eq!(rows.len(), full.len());
        for (a, b) in rows.iter().zip(full) {
            assert_eq!(*a, b);
        }
    }
    assert_eq!(rows.len(), COUNT);
    let flows = plant.flows();
    assert_eq!(flows.loads.len(), COUNT);
    assert_eq!(
        flows.loads.iter().map(|l| l.granted).sum::<u64>(),
        world.power
    );
    assert_eq!(flows.source_out.iter().sum::<u64>(), world.power);
    let links = &plant.grid().spec().links;
    assert_eq!(links.len(), flows.link_used.len());
    for (link, &used) in links.iter().zip(&flows.link_used) {
        assert!(used <= link.capacity);
        mix(hash, used);
    }
    for &v in &flows.source_out {
        mix(hash, v);
    }
    let mut energy = 0;
    let mut goods = 0;
    for (id, row) in rows.iter().enumerate() {
        assert_eq!(id, row.id);
        assert_eq!(row.energy_used % WATTS, 0);
        let done = row.energy_used / WATTS / duration(id, world.ring);
        let started = u64::from(STOCK) - row.remaining_batches;
        assert!(started >= done && started <= done + 1);
        goods += u64::from(row.input + row.output) + started - done;
        energy += row.energy_used;
        for value in [
            row.energy_used,
            row.next_seq,
            row.remaining_batches,
            u64::from(row.input),
            u64::from(row.output),
        ] {
            mix(hash, value);
        }
        if final_frame {
            let m = plant.machine(id);
            assert_eq!(row.input, m.input.count(1));
            assert_eq!(row.output, m.output.count(world.output));
            assert_eq!(m.remaining_batches(), row.remaining_batches);
            let state = m.capture();
            assert_eq!(row.energy_used, state.energy_used);
            assert_eq!(state.next_seq, row.next_seq);
            assert_eq!(state.batches.len() as u64, started - done);
            assert_eq!(
                state.batches.first().map_or(0, |b| b.progress_ms),
                row.energy_used / WATTS % duration(id, world.ring)
            );
        }
    }
    if let Some(f) = &world.cargo {
        goods += f.in_transit();
        mix(hash, f.in_transit());
        mix(hash, f.delivered());
    }
    assert_eq!(goods, COUNT as u64 * u64::from(STOCK));
    assert_eq!(energy, world.expected);
    mix(hash, plant.now_ms());
}
