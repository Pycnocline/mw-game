//! 玩法包清单校验、确定性拓扑排序、存档兼容策略与空玩法包加载/卸载验收测试。

use mw_runtime::{
    resolve_packs, BuildError, Builder, Context, MemoryStore, MissingPackPolicy, Module, ModuleSet,
    PackDep, PackError, PackManifest, Reader, SavedPacks, SemVer, System, Wake, WorldConfig,
    Writer,
};

const ENG: SemVer = SemVer::new(1, 2, 0);
const V1: SemVer = SemVer::new(1, 0, 0);

const fn sv(major: u32, minor: u32, patch: u32) -> SemVer {
    SemVer::new(major, minor, patch)
}

const fn base_pack(id: &'static str, version: SemVer) -> PackManifest {
    PackManifest {
        id,
        version,
        engine_min: V1,
        deps: &[],
        conflicts: &[],
        namespaces: &[],
        domains: &[],
    }
}

fn with_deps(id: &'static str, deps: &'static [PackDep]) -> PackManifest {
    PackManifest {
        deps,
        ..base_pack(id, V1)
    }
}

const fn dep(id: &'static str, min_version: SemVer) -> PackDep {
    PackDep { id, min_version }
}

struct EmptyPackSys(u64);
impl System for EmptyPackSys {
    type Snapshot = u64;
    fn name(&self) -> &'static str {
        "base:empty_pack"
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        self.0 += 1;
        ctx.changed();
        Wake::EveryTick
    }
    fn snapshot(&self) -> u64 {
        self.0
    }
    fn save(&self) -> Vec<u8> {
        self.0.to_le_bytes().to_vec()
    }
    fn restore(&self, ver: u32, bytes: &[u8]) -> Result<Self, String> {
        if ver != 1 {
            return Err("版本不符".into());
        }
        Ok(Self(u64::from_le_bytes(
            bytes.try_into().map_err(|_| "长度不符")?,
        )))
    }
}

struct EmptyPackMod;
impl Module for EmptyPackMod {
    fn id(&self) -> &'static str {
        "base:empty_pack"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(EmptyPackSys(0))
    }
}

fn roundtrip(saved: &SavedPacks) -> SavedPacks {
    let mut w = Writer::new();
    saved.encode(&mut w);
    let bytes = w.finish();
    let mut r = Reader::new(&bytes);
    let out = SavedPacks::decode(&mut r).unwrap();
    assert!(r.is_empty());
    out
}

#[test]
fn empty_pack_load_unload_reload_lifecycle() {
    let m = PackManifest {
        namespaces: &["empty_pack"],
        domains: &["base:empty_pack"],
        ..base_pack("empty_pack", V1)
    };
    let installed = resolve_packs(ENG, &[m]).unwrap();
    assert_eq!(installed.len(), 1);
    assert!(!installed.is_empty());
    assert!(installed.contains("empty_pack"));
    assert_eq!(installed.get("empty_pack").unwrap().version, V1);

    let mut store = MemoryStore::default();
    let mut w = ModuleSet::new()
        .add(EmptyPackMod)
        .build(WorldConfig::default())
        .unwrap();
    w.step().unwrap();
    w.step().unwrap();
    assert_eq!(w.snapshot::<u64>().map(|(_, &v)| v), Some(2));
    w.save(&mut store).unwrap();

    let decoded = roundtrip(&SavedPacks::from_plan(&installed));
    let unloaded = resolve_packs(ENG, &[]).unwrap();
    assert!(unloaded.is_empty());
    assert_eq!(
        decoded.verify_against(&unloaded, MissingPackPolicy::Refuse),
        Err(PackError::MissingRequiredPack("empty_pack".into(), V1))
    );
    assert_eq!(
        decoded
            .verify_against(&unloaded, MissingPackPolicy::KeepDormant)
            .unwrap(),
        vec!["empty_pack".to_owned()]
    );

    let mut bare = ModuleSet::new().build(WorldConfig::default()).unwrap();
    assert_eq!(
        bare.load(&mut store).unwrap().kept_domains,
        vec!["base:empty_pack".to_owned()]
    );
    bare.save(&mut store).unwrap();
    let merged = decoded.merge_with_plan(&unloaded);
    assert_eq!(merged.version_of("empty_pack"), Some(V1));

    let mut restored = ModuleSet::new()
        .add(EmptyPackMod)
        .build(WorldConfig::default())
        .unwrap();
    assert!(restored.load(&mut store).unwrap().kept_domains.is_empty());
    assert_eq!(restored.snapshot::<u64>().map(|(_, &v)| v), Some(2));
    assert!(merged
        .verify_against(&installed, MissingPackPolicy::Refuse)
        .unwrap()
        .is_empty());
}

#[test]
fn deterministic_topological_order_independent_of_input() {
    const D_CORE: &[PackDep] = &[dep("core_pack", V1)];
    let core = base_pack("core_pack", sv(1, 2, 0));
    let (beta, alpha) = (
        with_deps("beta_pack", D_CORE),
        with_deps("alpha_pack", D_CORE),
    );
    let zeta = base_pack("zeta_pack", V1);

    let p1 = resolve_packs(ENG, &[zeta, beta, alpha, core]).unwrap();
    let p2 = resolve_packs(ENG, &[alpha, core, zeta, beta]).unwrap();
    let ids = |p: &mw_runtime::PackPlan| p.ordered.iter().map(|m| m.id).collect::<Vec<_>>();
    assert_eq!(ids(&p1), ids(&p2));
    assert_eq!(
        ids(&p1),
        vec!["core_pack", "alpha_pack", "beta_pack", "zeta_pack"]
    );
}

#[test]
fn rejects_all_invalid_and_conflicting_manifests() {
    const D_MISS: &[PackDep] = &[dep("missing_pack", V1)];
    const D_NEW: &[PackDep] = &[dep("base_pack", sv(1, 5, 0))];
    const D_A: &[PackDep] = &[dep("pack_a", V1)];
    const D_B: &[PackDep] = &[dep("pack_b", V1)];
    use PackError as E;

    let ns = |id, n| PackManifest {
        namespaces: n,
        ..base_pack(id, V1)
    };
    let dm = |id, d| PackManifest {
        domains: d,
        ..base_pack(id, V1)
    };

    assert!(matches!(
        resolve_packs(ENG, &[base_pack("Bad-Id", V1)]),
        Err(E::InvalidId(..))
    ));
    let p = base_pack("dup_pack", V1);
    assert_eq!(
        resolve_packs(ENG, &[p, p]),
        Err(E::DuplicatePack("dup_pack".into()))
    );
    assert_eq!(
        resolve_packs(ENG, &[ns("pb", &["s_ns"]), ns("pa", &["s_ns"])]),
        Err(E::NamespaceConflict(
            "s_ns".into(),
            "pa".into(),
            "pb".into()
        ))
    );
    assert_eq!(
        resolve_packs(ENG, &[dm("pb", &["s:dom"]), dm("pa", &["s:dom"])]),
        Err(E::DomainConflict("s:dom".into(), "pa".into(), "pb".into()))
    );
    let hi = PackManifest {
        engine_min: sv(2, 0, 0),
        ..base_pack("pa", V1)
    };
    assert!(matches!(
        resolve_packs(ENG, &[hi]),
        Err(E::IncompatibleEngine(..))
    ));
    assert!(matches!(
        resolve_packs(ENG, &[with_deps("pa", D_MISS)]),
        Err(E::MissingDependency(..))
    ));
    assert!(matches!(
        resolve_packs(ENG, &[base_pack("base_pack", V1), with_deps("c", D_NEW)]),
        Err(E::IncompatibleDependency(..))
    ));
    let x1 = PackManifest {
        conflicts: &["beta"],
        ..base_pack("alpha", V1)
    };
    assert_eq!(
        resolve_packs(ENG, &[base_pack("beta", V1), x1]),
        Err(E::MutuallyExclusive("alpha".into(), "beta".into()))
    );
    assert_eq!(
        resolve_packs(ENG, &[with_deps("pack_b", D_A), with_deps("pack_a", D_B)]),
        Err(E::Cycle(vec!["pack_a".into(), "pack_b".into()]))
    );
}

#[test]
fn saved_packs_roundtrip_merge_and_reject_downgrade() {
    let a = base_pack("alpha", sv(1, 3, 0));
    let b = base_pack("beta", sv(2, 1, 0));
    let saved = SavedPacks::from_plan(&resolve_packs(ENG, &[a, b]).unwrap());
    assert_eq!(saved.len(), 2);
    assert!(!saved.is_empty());
    let decoded = roundtrip(&saved);
    assert_eq!(decoded, saved);

    let up = resolve_packs(ENG, &[base_pack("alpha", sv(1, 4, 0))]).unwrap();
    assert_eq!(
        decoded
            .verify_against(&up, MissingPackPolicy::KeepDormant)
            .unwrap(),
        vec!["beta".to_owned()]
    );
    let merged = decoded.merge_with_plan(&up);
    assert_eq!(merged.version_of("alpha"), Some(sv(1, 4, 0)));
    assert_eq!(merged.version_of("beta"), Some(sv(2, 1, 0)));

    let old = resolve_packs(ENG, &[base_pack("alpha", sv(1, 2, 0))]).unwrap();
    assert_eq!(
        decoded.verify_against(&old, MissingPackPolicy::KeepDormant),
        Err(PackError::SavedPackTooNew(
            "alpha".into(),
            sv(1, 3, 0),
            sv(1, 2, 0)
        ))
    );
    let maj = resolve_packs(ENG, &[a, base_pack("beta", sv(1, 9, 9))]).unwrap();
    assert_eq!(
        decoded.verify_against(&maj, MissingPackPolicy::Refuse),
        Err(PackError::SavedPackTooNew(
            "beta".into(),
            sv(2, 1, 0),
            sv(1, 9, 9)
        ))
    );
}
