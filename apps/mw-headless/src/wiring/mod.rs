//! 桌面之外的玩法装配。固定电网仍可单独运行，启用全套玩法时逐个登记独立存档域。
mod catalog;
mod measure;
mod more;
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
    let kiln = r#"{"id":"base:mini_kiln","controllers":["base:kiln_ctrl"],"cells":[
        {"at":[0,0,0],"blocks":["base:kiln_ctrl"]},
        {"at":[1,0,0],"blocks":["base:kiln_brick"]},
        {"at":[-1,0,0],"blocks":["base:kiln_port"],"port":"power","optional":false}]}"#;
    let names = ["base:kiln_ctrl", "base:kiln_brick", "base:kiln_port"].map(String::from);
    StructureModule::new(vec![kiln.into()], names.to_vec(), shards)
}

#[derive(Clone, Copy)]
struct Scenario {
    name: &'static str,
    id: &'static str,
    add: fn(&mut ModuleSet),
    ms: u64,
    commands: &'static [&'static str],
}

pub(super) fn extend(s: &mut ModuleSet, path: Option<&Path>) -> Result<(), String> {
    for c in catalog::catalog() {
        match c.id {
            "base:power" => continue,
            "base:structure" if path.is_some() => {
                let shards =
                    mw_content::load_dir(path.unwrap()).map_err(|e| format!("分片无效 {e:?}"))?;
                s.add(structure(shards));
            }
            _ => (c.add)(s),
        }
    }
    Ok(())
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
        self.apply_from(w, retry, 0)
    }
    fn apply_from(&self, w: &mut World, retry: bool, first: u64) -> Result<(), String> {
        for (op, &text) in self.commands.iter().enumerate() {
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
