//! WORLDEXT 实际命令记录的幂等、读档、线程与停用验证。
use mw_mod_worldext::{WorldExtModule, WorldExtSnapshot, WORLDEXT_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

fn build(threads: usize, enabled: bool) -> World {
    let mut set = ModuleSet::new();
    set.add(WorldExtModule);
    if !enabled {
        set.disable(WORLDEXT_ID);
    }
    set.build(WorldConfig {
        threads,
        seed: 17,
        ..Default::default()
    })
    .unwrap()
}

fn run(w: &mut World, player: u64, text: &str) -> Result<Vec<u8>, String> {
    let expected_revision = w.revision(WORLDEXT_ID).unwrap();
    let cmd = RawCmd {
        target: WORLDEXT_ID.into(),
        player,
        op: expected_revision + 1,
        expected_revision,
        payload: text.as_bytes().to_vec(),
    };
    let before = w.digest();
    let Ok(receipt) = w.submit(cmd.clone()) else {
        assert_eq!(before, w.digest());
        return Err(text.into());
    };
    let after = w.digest();
    assert_eq!(w.submit(cmd).unwrap(), receipt);
    assert_eq!(after, w.digest());
    Ok(receipt.output)
}

fn snap(w: &World) -> &WorldExtSnapshot {
    w.snapshot::<WorldExtSnapshot>().unwrap().1
}

fn reload(w: &World, threads: usize) -> World {
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut off = build(1, false);
    assert_eq!(
        off.load(&mut store).unwrap().kept_domains,
        vec![WORLDEXT_ID]
    );
    assert!(off.snapshot::<WorldExtSnapshot>().is_none());
    off.save(&mut store).unwrap();
    off.step().unwrap();
    let mut next = build(threads, true);
    next.load(&mut store).unwrap();
    assert_eq!(w.digest(), next.digest());
    next
}
use mw_mod_worldext::{Generators, EXTENDED, LEGACY};
use mw_world::{BlockId, Chunk, ChunkPos, Registry};
use mw_worldgen::{digest, Palette, WorldGen};

#[test]
fn old_world_keeps_original_terrain_and_edited_chunks() {
    let mut w = build(1, true);
    assert!(run(&mut w, 1, "generate home 0 3 0").is_err());
    run(&mut w, 1, "open 1").unwrap();
    let mut w = reload(&w, 2);
    assert!(run(&mut w, 1, "open 2").is_err());
    assert!(run(&mut w, 1, "generate reef 0 3 0").is_err());
    run(&mut w, 1, "generate home 0 3 0").unwrap();
    let pos = ChunkPos::new(0, 3, 0);
    let original = WorldGen::standard(17, Palette::register(&mut Registry::new()).unwrap());
    assert_eq!(
        snap(&w).latest.as_ref().unwrap().0.digest,
        digest(&original.chunk(pos))
    );
    let g = Generators::new(17).unwrap();
    let edit = Chunk::filled(BlockId(7));
    let expected = digest(&edit);
    assert_eq!(
        digest(&g.load_or_generate(LEGACY, "home", pos, Some(edit)).unwrap()),
        expected
    );
}

#[test]
fn each_region_uses_its_own_stages_and_saves_its_digest() {
    let g = Generators::new(17).unwrap();
    assert!(g
        .region(EXTENDED, "home")
        .unwrap()
        .stage_names()
        .contains(&"ruins"));
    assert_eq!(
        g.region(EXTENDED, "reef").unwrap().stage_names(),
        ["islands"]
    );
    assert_eq!(
        g.region(EXTENDED, "belt").unwrap().stage_names(),
        ["clumps"]
    );
    let roll = mw_ruins::SeededRolls { seed: 17 };
    let island = (-8..8)
        .find_map(|c| mw_ruins::island_in_cell(&Default::default(), &roll, c, 0))
        .unwrap();
    let [x, y, z] = island.center.map(|v| v as i32 >> 4);
    let play = |n, steps: &[u64]| {
        let mut w = build(n, true);
        run(&mut w, 1, "open 2").unwrap();
        assert!(run(&mut w, 1, "generate home 2147483647 0 0").is_err());
        for region in ["home", "near", "far", "deep", "belt"] {
            run(&mut w, 1, &format!("generate {region} -1 2 3")).unwrap();
            assert_eq!(snap(&w).latest.as_ref().unwrap().0.region, region);
        }
        run(&mut w, 1, &format!("generate reef {x} {y} {z}")).unwrap();
        let mut w = reload(&w, n);
        assert!(snap(&w)
            .latest
            .as_ref()
            .unwrap()
            .1
            .iter()
            .any(|(_, id)| id != mw_world::AIR));
        for dt in steps {
            w.advance(*dt).unwrap();
        }
        w.digest()
    };
    let expected = play(1, &[200]);
    for n in [2, 4, 8] {
        assert_eq!(expected, play(n, &[3, 41, 156]));
    }
}
