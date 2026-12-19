//! 世界生成器版本化散列、元数据钉选与多版本目录共存测试。

use mw_world::{ChunkPos, Registry};
use mw_worldgen::access::{digest, ChunkAccess};
use mw_worldgen::hash::{hash2, hash2_versioned, hash3, hash3_versioned, GENERATOR_VERSION};
use mw_worldgen::versioning::{
    read_pin, write_pin, GeneratorCatalog, GeneratorPin, DEFAULT_PRESET, RECORD_GENERATOR_PRESET,
    RECORD_GENERATOR_VERSION,
};
use mw_worldgen::{GenCtx, Palette, Stage, WorldGen};
use std::collections::BTreeMap;

struct VersionedAccentStage {
    version: u32,
}

impl Stage for VersionedAccentStage {
    fn name(&self) -> &'static str {
        "versioned-accent"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let h = hash3_versioned(self.version, ctx.seed, 9001, ox, oy, oz);
        let x = ox + (h & 15) as i64;
        let y = oy + ((h >> 4) & 15) as i64;
        let z = oz + ((h >> 8) & 15) as i64;
        let next = if chunk.get(x, y, z) == Some(ctx.palette.stone) {
            ctx.palette.dirt
        } else {
            ctx.palette.stone
        };
        chunk.set(x, y, z, next);
    }
}

#[test]
fn versioned_hash_keeps_v1_exact_and_diverges_for_v2() {
    let cases = [
        (0_i64, 1_u32, 0_i64, 0_i64, 0_i64),
        (42, 7, -16, 32, 48),
        (-999, 123, 15, -8, -1024),
    ];
    for (seed, purpose, x, y, z) in cases {
        assert_eq!(
            hash3_versioned(GENERATOR_VERSION, seed, purpose, x, y, z),
            hash3(seed, purpose, x, y, z)
        );
        assert_eq!(
            hash2_versioned(GENERATOR_VERSION, seed, purpose, x, z),
            hash2(seed, purpose, x, z)
        );
        assert_ne!(
            hash3_versioned(1, seed, purpose, x, y, z),
            hash3_versioned(2, seed, purpose, x, y, z)
        );
        assert_ne!(
            hash2_versioned(1, seed, purpose, x, z),
            hash2_versioned(2, seed, purpose, x, z)
        );
    }
}

#[test]
fn pin_defaults_round_trip_and_rejects_invalid_values() {
    let empty = BTreeMap::new();
    let default_pin = read_pin(&empty).unwrap();
    assert_eq!(default_pin.version, GENERATOR_VERSION);
    assert_eq!(default_pin.preset, DEFAULT_PRESET);

    let mut records = BTreeMap::new();
    let custom = GeneratorPin::new(2, "islands").unwrap();
    write_pin(&mut records, &custom);
    assert_eq!(
        records.get(RECORD_GENERATOR_VERSION).map(String::as_str),
        Some("2")
    );
    assert_eq!(
        records.get(RECORD_GENERATOR_PRESET).map(String::as_str),
        Some("islands")
    );
    assert_eq!(read_pin(&records).unwrap(), custom);

    for bad in ["0", "-1", "abc", "", " 2"] {
        let mut r = BTreeMap::new();
        r.insert(RECORD_GENERATOR_VERSION.to_owned(), bad.to_owned());
        assert!(read_pin(&r).is_err(), "expected error for version {bad:?}");
    }
    for bad in ["", "   "] {
        let mut r = BTreeMap::new();
        r.insert(RECORD_GENERATOR_PRESET.to_owned(), bad.to_owned());
        assert!(read_pin(&r).is_err(), "expected error for preset {bad:?}");
    }
    assert!(GeneratorPin::new(0, "standard").is_err());
    assert!(GeneratorPin::new(1, "   ").is_err());
}

#[test]
fn catalog_registers_dispatches_and_refuses_unknown_versions() {
    let mut catalog: GeneratorCatalog<(u32, i64, String)> = GeneratorCatalog::new();
    assert!(catalog.is_empty());
    assert_eq!(catalog.len(), 0);
    assert!(catalog
        .register(0, |seed, preset| Ok((0, seed, preset.to_owned())))
        .is_err());

    catalog
        .register(2, |seed, preset| Ok((2, seed, preset.to_owned())))
        .unwrap();
    catalog
        .register(1, |seed, preset| Ok((1, seed, preset.to_owned())))
        .unwrap();
    assert!(catalog
        .register(1, |seed, preset| Ok((1, seed, preset.to_owned())))
        .is_err());

    assert!(!catalog.is_empty());
    assert_eq!(catalog.len(), 2);
    assert_eq!(catalog.versions(), vec![1, 2]);
    assert!(catalog.supports(1));
    assert!(catalog.supports(2));
    assert!(!catalog.supports(3));

    let p1 = GeneratorPin::default();
    let p2 = GeneratorPin::new(2, "islands").unwrap();
    assert_eq!(
        catalog.create(&p1, 77).unwrap(),
        (1, 77, "standard".to_owned())
    );
    assert_eq!(
        catalog.create(&p2, 77).unwrap(),
        (2, 77, "islands".to_owned())
    );
    assert!(catalog
        .create(&GeneratorPin::new(3, "standard").unwrap(), 77)
        .is_err());
}

#[test]
fn coexisting_worldgen_versions_stay_deterministic_and_isolated() {
    let mut catalog: GeneratorCatalog<WorldGen> = GeneratorCatalog::new();
    catalog
        .register(1, |seed, _preset| {
            let mut reg = Registry::new();
            let palette = Palette::register(&mut reg)?;
            Ok(WorldGen::standard(seed, palette))
        })
        .unwrap();
    catalog
        .register(2, |seed, _preset| {
            let mut reg = Registry::new();
            let palette = Palette::register(&mut reg)?;
            let mut gen = WorldGen::standard(seed, palette);
            gen.stages
                .push(Box::new(VersionedAccentStage { version: 2 }));
            Ok(gen)
        })
        .unwrap();

    let seed = 2026_i64;
    let v1 = catalog.create(&GeneratorPin::default(), seed).unwrap();
    let v2 = catalog
        .create(&GeneratorPin::new(2, "extended").unwrap(), seed)
        .unwrap();

    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let baseline = WorldGen::standard(seed, palette);

    for pos in [
        ChunkPos::new(0, 0, 0),
        ChunkPos::new(-1, 2, 3),
        ChunkPos::new(4, 1, -2),
    ] {
        let d_v1 = digest(&v1.chunk(pos));
        let d_base = digest(&baseline.chunk(pos));
        let d_v2 = digest(&v2.chunk(pos));
        assert_eq!(d_v1, d_base);
        assert_eq!(d_v1, digest(&v1.chunk(pos)));
        assert_ne!(d_v1, d_v2);
    }
}
