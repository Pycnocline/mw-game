//! 权威必需玩法包清单、摘要校验与 `SavedPacks` 文本编解码测试。

use mw_runtime::{
    resolve_packs, PackDep, PackManifest, PackRequirements, RequiredPack, RequirementMismatch,
    SavedPacks, SemVer, ENGINE_VERSION,
};

const fn manifest(id: &'static str, version: SemVer, deps: &'static [PackDep]) -> PackManifest {
    PackManifest {
        id,
        version,
        engine_min: ENGINE_VERSION,
        deps,
        conflicts: &[],
        namespaces: &[],
        domains: &[],
    }
}

#[test]
fn engine_version_matches_package_version() {
    assert_eq!(ENGINE_VERSION.to_string(), env!("CARGO_PKG_VERSION"));
}

#[test]
fn empty_requirements_bind_engine_version_and_digest() {
    let a = PackRequirements::empty(ENGINE_VERSION);
    let b =
        PackRequirements::from_plan(ENGINE_VERSION, &resolve_packs(ENGINE_VERSION, &[]).unwrap());
    assert_eq!(a, b);
    assert!(a.required.is_empty());
    assert!(a.verify_digest());
    assert_ne!(a.digest, [0u8; 32]);
    let other_eng = PackRequirements::empty(SemVer::new(0, 3, 0));
    assert_ne!(a.digest, other_eng.digest);
    assert_eq!(
        a.verify_client(&other_eng),
        Err(RequirementMismatch::EngineVersion {
            expected: ENGINE_VERSION,
            actual: SemVer::new(0, 3, 0),
        })
    );
}

#[test]
fn requirements_order_and_digest_are_input_order_independent() {
    const DEP_A: &[PackDep] = &[PackDep {
        id: "alpha",
        min_version: ENGINE_VERSION,
    }];
    let a = manifest("alpha", ENGINE_VERSION, &[]);
    let b = manifest("beta", ENGINE_VERSION, DEP_A);
    let c = manifest("combat", ENGINE_VERSION, &[]);
    let p1 = resolve_packs(ENGINE_VERSION, &[a, b, c]).unwrap();
    let p2 = resolve_packs(ENGINE_VERSION, &[c, b, a]).unwrap();
    let r1 = PackRequirements::from_plan(ENGINE_VERSION, &p1);
    let r2 = PackRequirements::from_plan(ENGINE_VERSION, &p2);
    assert_eq!(r1, r2);
    assert_eq!(r1.ordered_ids(), vec!["alpha", "beta", "combat"]);
    assert!(r1.verify_client(&r2).is_ok());
}

#[test]
fn verify_client_reports_every_mismatch_kind() {
    let v2 = SemVer::new(0, 2, 0);
    let v3 = SemVer::new(0, 3, 0);
    let server = PackRequirements::from_entries(
        v2,
        vec![
            RequiredPack::new("alpha", v2),
            RequiredPack::new("beta", v2),
        ],
    );
    let missing = PackRequirements::from_entries(v2, vec![RequiredPack::new("alpha", v2)]);
    assert_eq!(
        server.verify_client(&missing),
        Err(RequirementMismatch::MissingPack {
            id: "beta".into(),
            expected: v2,
        })
    );
    let extra = PackRequirements::from_entries(
        v2,
        vec![
            RequiredPack::new("alpha", v2),
            RequiredPack::new("beta", v2),
            RequiredPack::new("gamma", v2),
        ],
    );
    assert_eq!(
        server.verify_client(&extra),
        Err(RequirementMismatch::UnexpectedPack {
            id: "gamma".into(),
            actual: v2,
        })
    );
    let bad_ver = PackRequirements::from_entries(
        v2,
        vec![
            RequiredPack::new("alpha", v2),
            RequiredPack::new("beta", v3),
        ],
    );
    assert_eq!(
        server.verify_client(&bad_ver),
        Err(RequirementMismatch::VersionMismatch {
            id: "beta".into(),
            expected: v2,
            actual: v3,
        })
    );
    let bad_order = PackRequirements::from_entries(
        v2,
        vec![
            RequiredPack::new("beta", v2),
            RequiredPack::new("alpha", v2),
        ],
    );
    assert_eq!(
        server.verify_client(&bad_order),
        Err(RequirementMismatch::OrderMismatch {
            expected: vec!["alpha".into(), "beta".into()],
            actual: vec!["beta".into(), "alpha".into()],
        })
    );
    let mut tampered = server.clone();
    tampered.digest[0] ^= 0xFF;
    assert_eq!(
        server.verify_client(&tampered),
        Err(RequirementMismatch::DigestMismatch {
            expected: server.digest,
            actual: tampered.digest,
        })
    );
}

#[test]
fn wire_round_trip_rejects_corruption_and_trailing_bytes() {
    let req = PackRequirements::from_entries(
        ENGINE_VERSION,
        vec![
            RequiredPack::new("farm", ENGINE_VERSION),
            RequiredPack::new("combat", SemVer::new(0, 2, 1)),
        ],
    );
    let bytes = req.to_bytes();
    assert_eq!(PackRequirements::from_bytes(&bytes).unwrap(), req);

    let mut bad_digest = bytes.clone();
    *bad_digest.last_mut().unwrap() ^= 1;
    assert!(PackRequirements::from_bytes(&bad_digest).is_err());

    let mut trailing = bytes;
    trailing.push(0);
    assert!(PackRequirements::from_bytes(&trailing).is_err());

    let empty = PackRequirements::empty(ENGINE_VERSION);
    assert_eq!(
        PackRequirements::from_bytes(&empty.to_bytes()).unwrap(),
        empty
    );
}

#[test]
fn saved_packs_text_round_trip_and_validation() {
    let empty = SavedPacks::decode_text("   ").unwrap();
    assert!(empty.is_empty());
    assert_eq!(empty.encode_text(), "");

    let plan = resolve_packs(
        ENGINE_VERSION,
        &[
            manifest("farm", ENGINE_VERSION, &[]),
            manifest("combat", SemVer::new(0, 2, 3), &[]),
        ],
    )
    .unwrap();
    let saved = SavedPacks::from_plan(&plan);
    let encoded = saved.encode_text();
    assert_eq!(encoded, "combat@0.2.3,farm@0.2.0");
    assert_eq!(SavedPacks::decode_text(&encoded).unwrap(), saved);

    assert!(SavedPacks::decode_text("BAD@0.2.0").is_err());
    assert!(SavedPacks::decode_text("farm@0.2").is_err());
    assert!(SavedPacks::decode_text("farm@0.2.0,farm@0.2.0").is_err());
    assert!(SavedPacks::decode_text("farm").is_err());
}
