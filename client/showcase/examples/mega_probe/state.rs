//! 只在计时窗口以外核对管线网格、在途内容和工业存档。
use mw_play::VoxelGame;
use mw_runtime::{StateStore, StoreError};
use mw_scene::voxel::ChunkMesh;
use mw_world::{BlockPos, BlockRegistry};
use std::collections::{BTreeMap, BTreeSet};

pub(super) const RADIUS: i32 = 32;

// 只计有严格落在方块内部的被索引顶点的格子，排除相邻面。验证送往绘制的网格，不推断遮挡。
pub(super) fn geometry<'a>(
    game: &VoxelGame,
    meshes: impl Iterator<Item = &'a ChunkMesh>,
    camera: [i32; 3],
) -> Result<(), String> {
    let [cx, cy, cz] = camera;
    let mut covered = BTreeSet::new();
    for mesh in meshes {
        let [x, y, z] = mesh.origin();
        for part in [&mesh.opaque, &mesh.translucent] {
            for &i in &part.indices {
                let [a, b, c] = part.vertices[i as usize].pos;
                if (y + b).floor() as i32 == cy
                    && a.fract() != 0.
                    && b.fract() != 0.
                    && c.fract() != 0.
                {
                    covered.insert(((x + a).floor() as i32, (z + c).floor() as i32));
                }
            }
        }
    }
    for name in ["base:cable", "base:pipe_t0"] {
        let id = game
            .registry()
            .lookup(name)
            .ok_or_else(|| format!("缺少方块 {name}"))?;
        let mut blocks = 0;
        let mut meshed = 0;
        for x in cx - RADIUS..=cx + RADIUS {
            for z in cz - RADIUS..=cz + RADIUS {
                if game.block(BlockPos::new(x, cy, z)) == Some(id) {
                    blocks += 1;
                    meshed += usize::from(covered.contains(&(x, z)));
                }
            }
        }
        println!("geometry={name} radius={RADIUS} blocks={blocks} meshed={meshed}");
    }
    Ok(())
}

#[derive(Default)]
struct Domains(BTreeMap<String, Vec<u8>>);

impl StateStore for Domains {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, StoreError> {
        Ok(self.0.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), StoreError> {
        self.0.insert(domain.into(), bytes.into());
        Ok(())
    }
}

fn hash(mut h: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        h = (h ^ u64::from(b)).wrapping_mul(0x100000001b3);
    }
    h
}

pub(super) fn snapshot(
    game: &mut VoxelGame,
    label: &str,
    lines: &super::traffic::Lines,
    camera: [i32; 3],
) -> Result<super::traffic::Balance, String> {
    let s = game.production_snapshot();
    let time = game.global_time_ms();
    let ind = game.industry().ok_or("未启用工厂")?;
    let mut domains = Domains::default();
    let errors = ind.save_state(&mut domains);
    if !errors.is_empty() {
        return Err(errors.join(", "));
    }
    let items = ind.items();
    let packets = ind.pipes().save_transit(|i| {
        ((i as usize) < items.len()).then(|| items.get(mw_items::ItemId(i)).key.clone())
    })?;
    let fluids = ind
        .fluid_pipes()
        .save_transit(|i| ind.fluid_key(i).map(String::from))?;
    domains.0.insert("pipes_items".into(), packets);
    domains.0.insert("pipes_fluids".into(), fluids);
    let mut h = hash(0xcbf29ce484222325, &time.to_le_bytes());
    for (key, bytes) in domains.0 {
        for field in [key.as_bytes(), bytes.as_slice()] {
            h = hash(h, &(field.len() as u64).to_le_bytes());
            h = hash(h, field);
        }
    }
    let [cx, cy, cz] = camera;
    let (mut generators, mut running, mut output) = (0, 0, 0u64);
    for x in cx - RADIUS..=cx + RADIUS {
        for z in cz - RADIUS..=cz + RADIUS {
            if let Some(g) = ind.generator_status(BlockPos::new(x, cy, z)) {
                generators += 1;
                running += usize::from(g.output > 0);
                output += g.output;
            }
        }
    }
    println!("snapshot={label} time_ms={time} machines={} terminals={} fuel={} stored={} item_routes={} items_in_transit={} fluid_in_transit={} local_generators={generators} running={running} output={output} digest={h:016x}",
        s.machines,s.power_terminals,s.fuel,s.stored,ind.pipes().run_count(),s.items_in_transit,s.fluid_in_transit);
    lines.balance(ind)
}
