//! 服务端 `TendAnimal` 命令测试：剪毛、挤奶、手喂繁殖、幼体拒收与催熟、以及重启持久化。

use crate::refs::{actor_list, actors_of};
use crate::rig::{rig, Saved, POS, TICKET};
use anyhow::Result;
use mw_mod_husbandry::host::{HusbandryHost, ANIMAL_DAIRY_KIND, ANIMAL_FLEECE_KIND};
use mw_mod_husbandry::{DIRECT_JUVENILE_MS, SHEAR_YIELD};
use mw_network::authority::{
    hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm,
    LiveClient,
};
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_save::DirStore;
use mw_session::PlayerId;
use mw_world::ChunkPos;

#[test]
fn tend_animal_command_round_trips_with_fixed_layout() {
    let cmd = AuthorityCommand::TendAnimal { actor_id: 42 };
    let bytes = cmd.encode().unwrap();
    assert_eq!(bytes.len(), 9);
    assert_eq!(bytes[0], 28);
    assert_eq!(AuthorityCommand::decode(&bytes).unwrap(), cmd);
    assert!(AuthorityCommand::decode(&bytes[..8]).is_err());
    assert!(AuthorityCommand::decode(&[&bytes[..], &[0]].concat()).is_err());
    assert_eq!(cmd.grant_chunk(), None);
    assert!(cmd.receipt_target_ok(ChunkPos::new(-3, 1, 7)));
}

#[tokio::test]
async fn shearing_fleece_sheep_gives_fleece_keeps_shears_and_persists_cooldown() -> Result<()> {
    let (group, ids) = actors_of(ANIMAL_FLEECE_KIND, 1, [1_500, 1_000, 500]);
    let r = rig(
        Saved {
            actors: group,
            ..Saved::default()
        },
        false,
    )
    .await?;
    r.give("shears", 1).await?;
    r.select(0).await?;
    r.tend(ids[0]).await?;
    let (_, _, count) = r.saved()?;
    assert_eq!(count("fleece"), SHEAR_YIELD);
    assert_eq!(count("shears"), 1);
    assert!(r.tend(ids[0]).await.is_err(), "冷却期内拒绝再次剪毛");

    // 落盘后重开服务，验证剪毛冷却仍生效。
    r.auth.save_at_boundary(&r.dir)?;
    let id = Identity::load_or_create(&r._home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, POS)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    let mut cfg = AuthorityConfig::new(&r.dir, grants);
    cfg.tick_ms = crate::rig::TICK_MS;
    cfg.packs = vec![mw_mod_husbandry::MANIFEST];
    let auth2 = AuthorityService::open(cfg)?;
    let srv2 = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth2.clone());
    let cli2 = LiveClient::new(srv2.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(srv2.run());
    let tend = AuthorityCommand::TendAnimal { actor_id: ids[0] };
    assert!(cli2
        .submit_command(Mode::Tcp, r.next(), &tend)
        .await
        .is_err());
    for _ in 0..61 {
        auth2.tick()?;
    }
    cli2.submit_command(Mode::Tcp, r.next(), &tend).await?;
    Ok(())
}

#[tokio::test]
async fn milking_dairy_cow_gives_milk_keeps_bucket_and_rejects_cooldown() -> Result<()> {
    let (group, ids) = actors_of(ANIMAL_DAIRY_KIND, 1, [1_500, 1_000, 500]);
    let r = rig(
        Saved {
            actors: group,
            ..Saved::default()
        },
        false,
    )
    .await?;
    r.give("bucket", 1).await?;
    r.select(0).await?;
    r.tend(ids[0]).await?;
    let (_, _, count) = r.saved()?;
    assert_eq!(count("milk"), 1);
    assert_eq!(count("bucket"), 1);
    assert!(r.tend(ids[0]).await.is_err(), "冷却期内拒绝再次挤奶");
    Ok(())
}

#[tokio::test]
async fn hand_feeding_breeds_juvenile_rejects_milk_and_accelerates_growth() -> Result<()> {
    let (group, ids) = actors_of(ANIMAL_DAIRY_KIND, 2, [1_500, 1_000, 500]);
    let r = rig(
        Saved {
            actors: group,
            ..Saved::default()
        },
        false,
    )
    .await?;
    r.give("fodder", 5).await?;
    r.give("bucket", 1).await?;
    r.select(0).await?;
    r.tend(ids[0]).await?;
    assert_eq!(r.saved()?.2("fodder"), 4);
    assert!(r.tend(ids[0]).await.is_err(), "已在繁殖意愿中拒绝重复喂食");
    r.tend(ids[1]).await?;
    let (bytes, alive, count) = r.saved()?;
    assert_eq!(alive, 3, "配对后应立即出生一头幼体");
    assert_eq!(count("fodder"), 3);

    let mut store = DirStore::open_readonly(&r.dir, &r.blocks)?;
    let list = actor_list(&mut store)?;
    let baby_id = list
        .into_iter()
        .find(|id| !ids.contains(id))
        .expect("baby actor present");

    // 幼体拒绝挤奶。
    r.select(1).await?;
    assert!(r.tend(baby_id).await.is_err(), "幼体不能挤奶");

    // 喂幼体缩短剩余成长期 25%。
    r.select(0).await?;
    r.tend(baby_id).await?;
    let (after_bytes, _, count2) = r.saved()?;
    assert_eq!(count2("fodder"), 2);
    let mut host = HusbandryHost::new();
    host.load(Some(&after_bytes), None)
        .map_err(anyhow::Error::msg)?;
    let rem = host
        .animal_status(baby_id, 0)
        .juvenile_remaining_ms
        .expect("baby still juvenile after 1 feed");
    assert!(rem < DIRECT_JUVENILE_MS, "喂食后剩余成长期应缩短: {rem}");
    assert!(
        r.tend(ids[0]).await.is_err(),
        "亲代繁殖冷却期内拒绝再次进入繁殖意愿"
    );
    assert_ne!(bytes, after_bytes);
    Ok(())
}

#[tokio::test]
async fn hunting_cleans_livestock_record() -> Result<()> {
    let (group, ids) = actors_of(ANIMAL_FLEECE_KIND, 1, [1_500, 1_000, 500]);
    let r = rig(
        Saved {
            actors: group,
            ..Saved::default()
        },
        false,
    )
    .await?;
    r.give("shears", 1).await?;
    r.select(0).await?;
    r.tend(ids[0]).await?;
    let (before, _, _) = r.saved()?;
    let mut h1 = HusbandryHost::new();
    h1.load(Some(&before), None).map_err(anyhow::Error::msg)?;
    assert!(h1.animal_status(ids[0], 0).wool_cooldown_ms > 0);

    r.cmd(AuthorityCommand::Attack { actor_id: ids[0] }).await?;
    let (after, alive, count) = r.saved()?;
    assert_eq!((alive, count("raw_meat")), (0, 2));
    let mut h2 = HusbandryHost::new();
    h2.load(Some(&after), None).map_err(anyhow::Error::msg)?;
    assert_eq!(h2.animal_status(ids[0], 0).wool_cooldown_ms, 0);
    Ok(())
}

#[tokio::test]
async fn free_range_fowl_lays_egg_drop_after_interval() -> Result<()> {
    use mw_mod_drops::{DropsModule, DropsSnapshot, DROPS_ID};
    use mw_mod_husbandry::host::ANIMAL_FOWL_KIND;
    use mw_mod_husbandry::EGG_LAY_INTERVAL_MS;
    use mw_runtime::{ModuleSet, StateStore, WorldConfig};
    use mw_save::{ChunkStore, WorldMeta};

    let (group, _ids) = actors_of(ANIMAL_FOWL_KIND, 1, [1_500, 1_000, 500]);
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let mut blocks = crate::rig::registry();
    let mut meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        seed: crate::rig::SEED,
        ..WorldMeta::default()
    };
    meta.records.insert("items.names".into(), "base:egg".into());
    let mut store = DirStore::create_generational(&dir, &blocks, meta)?;
    store.begin_batch();
    store.put(POS, &crate::rig::ground());
    for (name, bytes) in &group {
        store.write_state(name, bytes)?;
    }
    let mut modules = ModuleSet::new();
    modules.add(DropsModule);
    modules
        .build(WorldConfig::default())
        .unwrap()
        .save(&mut store)
        .unwrap();
    store.flush()?;
    drop(store);
    mw_mod_husbandry::host::ensure_blocks(&mut blocks).unwrap();

    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, POS)?;
    let mut cfg = AuthorityConfig::new(&dir, grants);
    cfg.tick_ms = crate::rig::TICK_MS;
    cfg.packs = vec![mw_mod_husbandry::MANIFEST];
    let auth = AuthorityService::open(cfg)?;
    let ticks = (EGG_LAY_INTERVAL_MS / u64::from(crate::rig::TICK_MS)) as u32 + 2;
    for _ in 0..ticks {
        auth.tick()?;
    }
    auth.save_at_boundary(&dir)?;
    let mut store = DirStore::open_readonly(&dir, &blocks)?;
    let mut modules = ModuleSet::new();
    modules.add(DropsModule);
    let mut world = modules.build(WorldConfig::default()).unwrap();
    world.load(&mut store).unwrap();
    let (_, snap) = world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap();
    assert_eq!(snap.drops.len(), 1, "散养成年家禽满间隔后应产蛋掉落");
    assert_eq!(snap.drops[0].count, 1);
    Ok(())
}
