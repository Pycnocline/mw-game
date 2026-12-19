//! 桌面之外的玩法装配。固定电网仍可单独运行，启用全套玩法时逐个登记独立存档域。
mod catalog;
pub(super) mod industry;
mod live;
#[cfg(test)]
mod matrix;
mod measure;
mod more;
#[cfg(test)]
mod pool;
#[cfg(test)]
mod tests;

pub(super) use measure::bench;
use mw_mod_machine::{AllocStrategy, MachineModule, RecipeSpec};
use mw_mod_structure::StructureModule;
use mw_runtime::{ModuleSet, RawCmd, World, WorldConfig};
use std::path::Path;

fn machine() -> MachineModule {
    MachineModule::new(
        AllocStrategy::Flow,
        vec![RecipeSpec {
            id: 1,
            name: "base:stamp_copper_plate".into(),
            min_tier: 1,
            inputs: vec![(1, 2)],
            outputs: vec![(2, 1)],
            duration_ms: 1000,
            power: 20,
        }],
    )
}

fn structure(shards: Vec<mw_content::Shard>) -> StructureModule {
    use mw_mod_structure::{KILN_BLOCKS, MINI_KILN};
    StructureModule::new(
        vec![MINI_KILN.into()],
        KILN_BLOCKS.map(String::from).to_vec(),
        shards,
    )
}

#[derive(Clone, Copy)]
struct Scenario {
    name: &'static str,
    id: &'static str,
    add: fn(&mut ModuleSet),
    ms: u64,
    commands: &'static [&'static str],
}

pub(super) fn line(s: &mut ModuleSet) {
    s.add(machine()).add(mw_mod_settle::SettleModule::default());
}
pub(super) fn extend(
    s: &mut ModuleSet,
    path: Option<&Path>,
    terrain: Option<&crate::terrain::Terrain>,
) -> Result<(), String> {
    if let Some(t) = terrain {
        t.install(s);
    }
    for c in catalog::catalog() {
        match c.id {
            "base:power" => continue,
            "base:automation" => {
                s.add(mw_mod_automation::Connected(live::observe));
            }
            "base:machine" => {
                s.add(machine().wired());
            }
            "base:survey" | "base:worldext" if terrain.is_some() => continue,
            "base:structure" if path.is_some() => {
                let shards =
                    mw_content::load_dir(path.unwrap()).map_err(|e| format!("分片无效 {e:?}"))?;
                s.add(structure(shards));
            }
            _ => (c.add)(s),
        }
    }
    pair(s);
    Ok(())
}

fn pair(s: &mut ModuleSet) {
    const PAGE_SIZE: usize = 512;
    s.guard(live::check_site);
    s.coordinate_with_pool::<mw_mod_machine::MachineSystem, mw_mod_power::Blocks>(
        mw_mod_machine::MACHINE_ID,
        mw_mod_power::BLOCK_POWER_ID,
        |machines, blocks, now, pool| {
            if machines.circuit_time() == now {
                return (false, false);
            }
            let terminals = machines.shared_terminals();
            let paged = terminals.len() >= PAGE_SIZE;
            let changed = blocks.settle_shared(now, terminals, |nodes, factory| {
                machines.settle_shared_circuit(now, nodes, |plant| {
                    // 电网和负载借到同一工厂，沿用日照、燃料、储能与负载分配规则。
                    plant.exchange_grid(&mut factory.plant);
                    std::mem::swap(plant, &mut factory.plant);
                    if !paged {
                        factory.tick_to(now)
                    } else if let Some(pool) = pool {
                        pool.install(|| factory.tick_parallel(now, &mw_headless::Pages, PAGE_SIZE))
                    } else {
                        factory.tick_parallel(now, &mw_headless::SerialPages, PAGE_SIZE)
                    }
                    .expect("机器时钟单调");
                    plant.advance_to(now).expect("电网时钟单调");
                    std::mem::swap(plant, &mut factory.plant);
                    plant.exchange_grid(&mut factory.plant);
                });
            });
            (true, changed)
        },
    );
}

impl Scenario {
    fn build(&self, n: usize) -> Result<World, String> {
        let mut set = ModuleSet::new();
        (self.add)(&mut set);
        set.build(WorldConfig {
            threads: n,
            seed: 42,
            ..Default::default()
        })
        .map_err(|e| format!("{} 装配 {e:?}", self.name))
    }
    fn apply(&self, w: &mut World, retry: bool) -> Result<(), String> {
        self.apply_from(w, retry, 0, false)
    }
    fn apply_from(&self, w: &mut World, retry: bool, first: u64, full: bool) -> Result<(), String> {
        for (op, &text) in self.commands.iter().enumerate() {
            // 单模块试验用独立电源，全套回放只能消耗已布线的电能。
            if self.id == "base:machine" && text.starts_with("power ") && full {
                continue;
            }
            let text = if full && self.id == "base:automation" && text.starts_with("stock ") {
                "bind 0 0 0 base:coal 1 0 0 0 2 0 0 4"
            } else {
                text
            };
            let cmd = RawCmd {
                target: self.id.into(),
                player: match self.id {
                    "base:economy" if text.starts_with("observe ") => 0,
                    "base:chronicle" if !text.starts_with('!') => 0,
                    _ => 1,
                },
                op: first + op as u64 + 1,
                expected_revision: w.revision(self.id).ok_or(self.id)?,
                payload: text.as_bytes().to_vec(),
            };
            let a = w
                .submit(cmd.clone())
                .map_err(|e| format!("{} {text} {e:?}", self.id))?;
            if retry && w.submit(cmd) != Ok(a) {
                return Err(format!("{} 重试结果变化", self.name));
            }
        }
        Ok(())
    }
}

pub(super) fn known(id: &str, all: bool) -> bool {
    id == mw_mod_power::POWER_ID || all && catalog::catalog().iter().any(|c| c.id == id)
}

pub(super) fn mounted_ids(gameplay: bool, line: bool, disabled: &[String]) -> Vec<String> {
    let mut ids = vec![mw_mod_power::POWER_ID.to_string()];
    if gameplay {
        for c in catalog::catalog() {
            if c.id != mw_mod_power::POWER_ID {
                ids.push(c.id.to_string());
            }
        }
    } else if line {
        ids.push("base:machine".into());
        ids.push("base:settle".into());
    }
    ids.retain(|id| !disabled.contains(id));
    ids
}
