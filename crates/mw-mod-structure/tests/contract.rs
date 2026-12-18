//! 多方块结构接线模块五类必测项与分片冻结认领验收（#786 第 12 条 / #814）。

use mw_content::load_dir;
use mw_mod_structure::{StructureChanged, StructureModule, StructureSnapshot, STRUCTURE_ID};
use mw_runtime::{
    BuildError, Builder, CommandError, Context, Module, ModuleSet, RawCmd, Stage, System, Wake,
    WorldConfig,
};
use std::path::Path;
use std::sync::{Arc, Mutex};

const BP_JSON: &str = r#"{
  "id": "base:mini_kiln",
  "controllers": ["base:kiln_ctrl"],
  "cells": [
    { "at": [0, 0, 0], "blocks": ["base:kiln_ctrl"] },
    { "at": [1, 0, 0], "blocks": ["base:kiln_brick"] },
    { "at": [-1, 0, 0], "blocks": ["base:kiln_port"], "port": "power", "optional": false }
  ]
}"#;

fn sample_module() -> StructureModule {
    let fixture_dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../mw-content/tests/fixtures/shard_ok");
    let shards = load_dir(&fixture_dir).unwrap();
    let blocks = vec![
        "base:kiln_ctrl".to_owned(),
        "base:kiln_brick".to_owned(),
        "base:kiln_port".to_owned(),
    ];
    StructureModule::new(vec![BP_JSON.to_owned()], blocks, shards)
}

struct Observer(Arc<Mutex<Vec<(usize, usize)>>>);
impl System for Observer {
    type Snapshot = ();
    fn name(&self) -> &'static str {
        "base:struct_obs"
    }
    fn stage(&self) -> Stage {
        Stage::Sim
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let mut out = self.0.lock().unwrap();
        for (_, ev) in ctx.events::<StructureChanged>() {
            out.push((ev.formed, ev.tracked));
        }
        Wake::EveryTick
    }
    fn snapshot(&self) {}
    fn save(&self) -> Vec<u8> {
        vec![]
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Ok(Self(self.0.clone()))
    }
}

struct ObsMod(Arc<Mutex<Vec<(usize, usize)>>>);
impl Module for ObsMod {
    fn id(&self) -> &'static str {
        "base:obs"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(Observer(self.0.clone()))
    }
}

fn place_cmd(op: u64, rev: u64, x: i32, y: i32, z: i32, block: &str) -> RawCmd {
    RawCmd {
        player: 1,
        op,
        expected_revision: rev,
        target: STRUCTURE_ID.into(),
        payload: format!("place {x} {y} {z} {block}").into_bytes(),
    }
}

struct TickSys(u64);
impl System for TickSys {
    type Snapshot = u64;
    fn name(&self) -> &'static str {
        "base:tick_peer"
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
    fn restore(&self, _: u32, b: &[u8]) -> Result<Self, String> {
        Ok(Self(u64::from_le_bytes(b.try_into().map_err(|_| "bad")?)))
    }
}

struct PeerMod;
impl Module for PeerMod {
    fn id(&self) -> &'static str {
        "base:tick_peer"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(TickSys(0))
    }
}

#[test]
fn shard_registration_multiblock_events_and_idempotency() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mut set = ModuleSet::new();
    set.add(sample_module())
        .add(PeerMod)
        .add(ObsMod(seen.clone()));
    let mut w = set
        .build(WorldConfig {
            tick_ms: 50,
            threads: 4,
            seed: 1,
        })
        .unwrap();

    // 验证分片条目与蓝图方块均已按字典序冻结进底座注册表
    assert!(w.handle("block", "base:demo_ore").is_some());
    assert!(w.handle("item", "base:demo_gear").is_some());
    assert!(w.handle("block", "base:kiln_ctrl").is_some());

    // 幂等与冲突/过期校验
    let c1 = place_cmd(1, 0, 0, 10, 0, "base:kiln_ctrl");
    let r1 = w.submit(c1.clone()).unwrap();
    assert_eq!(w.submit(c1).unwrap(), r1);
    assert_eq!(
        w.submit(place_cmd(1, 1, 0, 10, 0, "base:kiln_brick")),
        Err(CommandError::Conflict)
    );
    assert_eq!(
        w.submit(place_cmd(2, 0, 1, 10, 0, "base:kiln_brick")),
        Err(CommandError::Stale {
            expected: 0,
            actual: 1
        })
    );

    // 补齐剩余两块使其成形，再拆掉一块使其解体
    w.submit(place_cmd(2, 1, 1, 10, 0, "base:kiln_brick"))
        .unwrap();
    w.submit(place_cmd(3, 2, -1, 10, 0, "base:kiln_port"))
        .unwrap();
    w.step().unwrap();
    let (_, snap) = w.snapshot_of::<StructureSnapshot>(STRUCTURE_ID).unwrap();
    assert_eq!(snap.formed, 1);
    assert_eq!(snap.tracked, 1);
    assert_eq!(snap.blocks, 3);
    assert_eq!(seen.lock().unwrap().last().copied(), Some((1, 1)));

    let rev = w.revision(STRUCTURE_ID).unwrap();
    w.submit(RawCmd {
        player: 1,
        op: 4,
        expected_revision: rev,
        target: STRUCTURE_ID.into(),
        payload: b"remove 1 10 0".to_vec(),
    })
    .unwrap();
    w.step().unwrap();
    let (_, snap2) = w.snapshot_of::<StructureSnapshot>(STRUCTURE_ID).unwrap();
    assert_eq!(snap2.formed, 0);
    assert_eq!(seen.lock().unwrap().last().copied(), Some((0, 1)));
}

#[test]
fn thread_independence_segmented_advance_and_disable() {
    let run = |threads: usize, segmented: bool| {
        let mut set = ModuleSet::new();
        set.add(sample_module()).add(PeerMod);
        let mut w = set
            .build(WorldConfig {
                tick_ms: 50,
                threads,
                seed: 9,
            })
            .unwrap();
        w.submit(place_cmd(1, 0, 0, 5, 0, "base:kiln_ctrl"))
            .unwrap();
        w.submit(place_cmd(2, 1, 1, 5, 0, "base:kiln_brick"))
            .unwrap();
        w.submit(place_cmd(3, 2, -1, 5, 0, "base:kiln_port"))
            .unwrap();
        if segmented {
            for _ in 0..20 {
                w.step().unwrap();
            }
        } else {
            w.advance(1_000).unwrap();
        }
        (
            w.digest(),
            *w.snapshot_of::<StructureSnapshot>(STRUCTURE_ID).unwrap().1,
        )
    };

    let (d1, s1) = run(1, true);
    let (d4, s4) = run(4, true);
    let (d8, s8) = run(8, true);
    let (d_adv, s_adv) = run(4, false);
    assert_eq!(s1.formed, 1);
    assert_eq!((d1, s1), (d4, s4));
    assert_eq!((d1, s1), (d8, s8));
    assert_eq!((d1, s1), (d_adv, s_adv));

    // 关闭本模块后同级模块照常运行
    let mut trimmed = ModuleSet::new();
    trimmed
        .add(sample_module())
        .add(PeerMod)
        .disable(STRUCTURE_ID);
    let mut w = trimmed.build(WorldConfig::default()).unwrap();
    w.advance(500).unwrap();
    assert_eq!(w.snapshot::<u64>().unwrap().1, &10);
}

#[test]
fn system_save_restore_roundtrip() {
    let module = sample_module();
    let mut sys = module.create_system().unwrap();
    sys.command(0, b"place 0 5 0 base:kiln_ctrl").unwrap();
    sys.command(0, b"place 1 5 0 base:kiln_brick").unwrap();
    sys.command(0, b"place -1 5 0 base:kiln_port").unwrap();
    let snap_before = sys.snapshot();
    assert_eq!(snap_before.formed, 1);

    let saved = sys.save();
    let restored = module.create_system().unwrap().restore(1, &saved).unwrap();
    assert_eq!(restored.snapshot().formed, 1);
    assert_eq!(restored.snapshot().blocks, 3);
    assert_eq!(restored.save(), saved);
    assert!(module.create_system().unwrap().restore(2, &saved).is_err());
}
