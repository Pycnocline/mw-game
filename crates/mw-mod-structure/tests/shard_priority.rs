//! 内建内容与在同一分片中继续扩展档位的条目同时启用。
use mw_content::{Shard, ShardEntry};
use mw_mod_structure::register_shards;
use mw_runtime::{BuildError, Builder, Module, ModuleSet, RegistryError, WorldConfig};

const FIRST: [&str; 10] = [
    "furnace",
    "press",
    "crusher",
    "lathe_t1",
    "wire_drawer_t1",
    "former_t1",
    "assembler",
    "cooler_t2",
    "electrolyzer_t1",
    "water_pump_t1",
];

fn pack(kind: &str) -> Shard {
    Shard {
        group: "industry".into(),
        entries: FIRST
            .into_iter()
            .chain(["press_t2"])
            .map(|name| ShardEntry {
                id: format!("base:{name}"),
                kind: kind.into(),
                tier: None,
                provisional: false,
                fields: Default::default(),
            })
            .collect(),
    }
}

struct Combined {
    first: bool,
    kind: &'static str,
    duplicate: bool,
}
impl Module for Combined {
    fn id(&self) -> &'static str {
        "base:combined"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let builtins = |b: &mut Builder| {
            b.registry()
                .ids("block", FIRST.map(|id| format!("base:{id}")))
        };
        if self.first {
            builtins(b)?;
        }
        let shard = pack(self.kind);
        register_shards(b, std::slice::from_ref(&shard))?;
        if self.duplicate {
            register_shards(b, &[shard])?;
        }
        if !self.first {
            builtins(b)?;
        }
        Ok(())
    }
}

#[test]
fn ten_existing_machines_and_an_extension_keep_the_same_handles() {
    let build = |first| {
        ModuleSet::new()
            .add(Combined {
                first,
                kind: "block",
                duplicate: false,
            })
            .build(WorldConfig::default())
            .unwrap()
    };
    let a = build(true);
    let b = build(false);
    assert_eq!(a.names("block"), b.names("block"));
    assert_eq!(a.names("block").unwrap().names().len(), 11);
    for e in pack("block").entries {
        assert!(a.handle("block", &e.id).is_some());
    }
}

#[test]
fn repeated_shards_and_kind_mismatches_are_errors() {
    for (kind, duplicate) in [("block", true), ("item", false)] {
        let result = ModuleSet::new()
            .add(Combined {
                first: false,
                kind,
                duplicate,
            })
            .build(WorldConfig::default());
        assert!(matches!(
            result,
            Err(BuildError::Registry(RegistryError::DuplicateId { .. }))
        ));
    }
}
