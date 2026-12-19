//! 元数据 v1/v2/v3 兼容、`World::load_with_policy` 策略与自定义玩法包命名空间集成测试。

use mw_runtime::{
    resolve_packs, valid_id, valid_id_with_namespaces, BuildError, Builder, Context, MemoryStore,
    MissingPackPolicy, Module, ModuleSet, NameTable, PackError, PackManifest, RegistryBuilder,
    RegistryError, SaveError, SemVer, StateStore, System, Wake, WorldConfig, Writer,
};

const ENG: SemVer = SemVer::new(1, 0, 0);
const V1: SemVer = SemVer::new(1, 0, 0);
const V1_1: SemVer = SemVer::new(1, 1, 0);

const fn pack(
    id: &'static str,
    version: SemVer,
    namespaces: &'static [&'static str],
    domains: &'static [&'static str],
) -> PackManifest {
    PackManifest {
        id,
        version,
        engine_min: V1,
        deps: &[],
        conflicts: &[],
        namespaces,
        domains,
    }
}

struct CounterSys {
    name: &'static str,
    val: u64,
}
impl System for CounterSys {
    type Snapshot = u64;
    fn name(&self) -> &'static str {
        self.name
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        self.val += 1;
        ctx.changed();
        Wake::EveryTick
    }
    fn snapshot(&self) -> u64 {
        self.val
    }
    fn save(&self) -> Vec<u8> {
        self.val.to_le_bytes().to_vec()
    }
    fn restore(&self, ver: u32, bytes: &[u8]) -> Result<Self, String> {
        if ver != 1 {
            return Err("版本不符".into());
        }
        Ok(Self {
            name: self.name,
            val: u64::from_le_bytes(bytes.try_into().map_err(|_| "长度不符")?),
        })
    }
}

struct PackMod {
    id: &'static str,
    item: Option<&'static str>,
}
impl Module for PackMod {
    fn id(&self) -> &'static str {
        self.id
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        if let Some(item_id) = self.item {
            b.registry().kind("item");
            b.registry().ids("item", [item_id.to_owned()])?;
        }
        b.system(CounterSys {
            name: self.id,
            val: 0,
        })
    }
}

fn meta_version(store: &mut MemoryStore) -> u32 {
    let bytes = store.read_state("runtime-meta").unwrap().unwrap();
    u32::from_le_bytes(bytes[..4].try_into().unwrap())
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

#[test]
fn metadata_v1_and_v2_upgrade_cleanly_to_v3() {
    let mut dom = Writer::new();
    dom.u32(1).bytes(&77u64.to_le_bytes());
    let dom_bytes = dom.finish();
    let checksum = fnv1a64(&dom_bytes);

    let mut v2 = Writer::new();
    v2.u32(2).u64(50).u64(0).u32(0).u32(0);
    v2.u32(1).str("base:core").u32(1);
    v2.str("base:core").u64(2).u8(1).u64(51).u8(0).u64(checksum);

    let mut store = MemoryStore::default();
    store.write_state("base-core", &dom_bytes).unwrap();
    store.write_state("runtime-meta", &v2.finish()).unwrap();

    let plan = resolve_packs(ENG, &[pack("core", V1, &[], &["base:core"])]).unwrap();
    let mut w = ModuleSet::new()
        .add(PackMod {
            id: "base:core",
            item: None,
        })
        .with_pack_plan(plan)
        .build(WorldConfig::default())
        .unwrap();
    let report = w.load(&mut store).unwrap();
    assert!(report.kept_domains.is_empty());
    assert!(report.dormant_packs.is_empty());
    assert_eq!(w.snapshot_of::<u64>("base:core"), Some((2, &77)));

    w.save(&mut store).unwrap();
    assert_eq!(meta_version(&mut store), 3);
    let mut reload = ModuleSet::new()
        .add(PackMod {
            id: "base:core",
            item: None,
        })
        .build(WorldConfig::default())
        .unwrap();
    reload.load(&mut store).unwrap();
    assert_eq!(reload.saved_packs().version_of("core"), Some(V1));
}

#[test]
fn load_with_policy_handles_refuse_keep_dormant_and_downgrade() {
    let m_v1 = pack("alpha", V1, &["alpha"], &["alpha:state"]);
    let m_v11 = pack("alpha", V1_1, &["alpha"], &["alpha:state"]);
    let plan_v1 = resolve_packs(ENG, &[m_v1]).unwrap();
    let plan_v11 = resolve_packs(ENG, &[m_v11]).unwrap();
    let plan_empty = resolve_packs(ENG, &[]).unwrap();

    let mut store = MemoryStore::default();
    let mut w = ModuleSet::new()
        .with_pack_plan(plan_v11.clone())
        .add(PackMod {
            id: "alpha:state",
            item: Some("alpha:widget"),
        })
        .build(WorldConfig::default())
        .unwrap();
    w.step().unwrap();
    w.save(&mut store).unwrap();
    assert_eq!(meta_version(&mut store), 3);

    // Refuse policy rejects missing pack and leaves world untouched.
    let mut bare = ModuleSet::new().build(WorldConfig::default()).unwrap();
    bare.advance(500).unwrap();
    let before = bare.digest();
    assert_eq!(
        bare.load_with_policy(&mut store, &plan_empty, MissingPackPolicy::Refuse),
        Err(SaveError::Pack(PackError::MissingRequiredPack(
            "alpha".into(),
            V1_1
        )))
    );
    assert_eq!(bare.digest(), before);

    // KeepDormant preserves domain, persisted custom-namespace names, and version across save.
    let report = bare
        .load_with_policy(&mut store, &plan_empty, MissingPackPolicy::KeepDormant)
        .unwrap();
    assert_eq!(report.kept_domains, vec!["alpha:state".to_owned()]);
    assert_eq!(report.dormant_packs, vec!["alpha".to_owned()]);
    assert_eq!(
        bare.persisted_names("item"),
        Some(["alpha:widget".to_owned()].as_slice())
    );
    assert_eq!(bare.saved_packs().version_of("alpha"), Some(V1_1));
    bare.save(&mut store).unwrap();

    // Downgrade (saved 1.1.0 > installed 1.0.0) is rejected atomically.
    let mut old = ModuleSet::new()
        .with_pack_plan(plan_v1.clone())
        .add(PackMod {
            id: "alpha:state",
            item: Some("alpha:widget"),
        })
        .build(WorldConfig::default())
        .unwrap();
    let old_before = old.digest();
    assert_eq!(
        old.load_with_policy(&mut store, &plan_v1, MissingPackPolicy::KeepDormant),
        Err(SaveError::Pack(PackError::SavedPackTooNew(
            "alpha".into(),
            V1_1,
            V1
        )))
    );
    assert_eq!(old.digest(), old_before);

    // Reinstalling 1.1.0 restores state and clears dormant/kept lists.
    let mut back = ModuleSet::new()
        .with_pack_plan(plan_v11.clone())
        .add(PackMod {
            id: "alpha:state",
            item: Some("alpha:widget"),
        })
        .build(WorldConfig::default())
        .unwrap();
    let back_report = back
        .load_with_policy(&mut store, &plan_v11, MissingPackPolicy::Refuse)
        .unwrap();
    assert!(back_report.kept_domains.is_empty());
    assert!(back_report.dormant_packs.is_empty());
    assert_eq!(back.snapshot_of::<u64>("alpha:state"), Some((1, &1)));
    assert!(back.handle("item", "alpha:widget").is_some());
}

#[test]
fn custom_namespaces_require_explicit_declaration() {
    assert!(valid_id("base:stone"));
    assert!(valid_id("material:iron"));
    assert!(!valid_id("custom:gear"));
    assert!(valid_id_with_namespaces("custom:gear", &["custom"]));
    assert!(!valid_id_with_namespaces("other:gear", &["custom"]));

    let mut reg = RegistryBuilder::default();
    reg.kind("item");
    assert_eq!(
        reg.ids("item", ["custom:gear".to_owned()]),
        Err(RegistryError::InvalidId("custom:gear".into()))
    );
    assert_eq!(
        reg.shard_id("item", "custom:shard"),
        Err(RegistryError::InvalidId("custom:shard".into()))
    );
    assert_eq!(
        reg.allow_namespace("Bad-NS"),
        Err(RegistryError::InvalidNamespace("Bad-NS".into()))
    );
    let plan = resolve_packs(ENG, &[pack("custom", V1, &["custom"], &[])]).unwrap();
    reg.allow_plan(&plan).unwrap();
    reg.ids("item", ["custom:gear".to_owned()]).unwrap();
    reg.shard_id("item", "custom:shard").unwrap();
    let frozen = reg.freeze().unwrap();
    assert!(frozen.handle("item", "custom:gear").is_some());
    assert!(frozen.handle("item", "custom:shard").is_some());

    assert!(NameTable::from_names(vec!["custom:gear".into()]).is_err());
    assert!(NameTable::from_names_with_namespaces(vec!["custom:gear".into()], &["custom"]).is_ok());

    // Undeclared custom namespace is also rejected in ModuleSet::build.
    let err = ModuleSet::new()
        .add(PackMod {
            id: "unregistered:sys",
            item: None,
        })
        .build(WorldConfig::default());
    assert!(matches!(err, Err(BuildError::Invalid(id)) if id == "unregistered:sys"));
}
