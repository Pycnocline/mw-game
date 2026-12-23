//! 联机受击同步测试：服务端近战或爆炸造成伤害后，客户端收到的 `hurt_seq` 递增。

use super::rig::*;
use anyhow::Result;
use mw_mod_blast::{CHARGE_BLOCK, CHARGE_LIT_BLOCK};
use mw_network::authority::AuthorityCommand;
use mw_save::ChunkStore;
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::sync::Arc;

fn blast_chunks() -> Vec<ChunkPos> {
    (-1..=1)
        .flat_map(|x| (-1..=1).flat_map(move |y| (-1..=1).map(move |z| ChunkPos::new(x, y, z))))
        .collect()
}

async fn blast_rig() -> Result<Rig> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let mut blocks = Registry::new();
    blocks
        .register(BlockDef::solid("base:dirt", 1))
        .map_err(anyhow::Error::msg)?;
    blocks
        .register(BlockDef::solid(CHARGE_BLOCK, 2))
        .map_err(anyhow::Error::msg)?;
    blocks
        .register(BlockDef::solid(CHARGE_LIT_BLOCK, 3))
        .map_err(anyhow::Error::msg)?;
    blocks
        .register(BlockDef::solid("base:stone", 4))
        .map_err(anyhow::Error::msg)?;
    let meta = mw_save::WorldMeta {
        spawn: Some([0, 9, 0]),
        seed: SEED,
        ..mw_save::WorldMeta::default()
    };
    let mut store = mw_save::DirStore::create_generational(&dir, &blocks, meta)?;
    store.begin_batch();
    for pos in blast_chunks() {
        let mut chunk = Chunk::default();
        if pos.y == 0 {
            for x in 0..16 {
                for z in 0..16 {
                    chunk.set(LocalPos::new(x, 8, z), BlockId(1));
                }
            }
        }
        store.put(pos, &chunk);
    }
    let mut env = mw_world::environment::Environment::new(mw_world::environment::DEFAULT_DAY_MS)
        .map_err(anyhow::Error::msg)?;
    env.set_time_of_day(
        mw_world::environment::TimeOfDay::Midnight.phase_ms(mw_world::environment::DEFAULT_DAY_MS),
    );
    mw_runtime::StateStore::write_state(&mut store, mw_save::ENVIRONMENT_DOMAIN, &env.to_bytes())?;
    let mut host = mw_mod_combat::host::CombatHost::open(SEED as u64, 0, None, &Nobody)
        .unwrap()
        .0;
    host.player_struck(0, 7);
    mw_runtime::StateStore::write_state(
        &mut store,
        mw_mod_combat::host::COMBAT_STATE_DOMAIN,
        &host.save(),
    )?;
    let mut modules = mw_runtime::ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    modules
        .build(mw_runtime::WorldConfig::default())
        .unwrap()
        .save(&mut store)
        .unwrap();
    store.flush()?;

    let packs = vec![mw_mod_combat::MANIFEST, mw_mod_economy::MANIFEST];
    let items = Arc::new(super::items::item_table(&packs));
    let id = mw_network::identity::Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = mw_network::authority::AuthorityGrants::new();
    for pos in blast_chunks() {
        grants.grant(
            mw_network::authority::hash_ticket(&TICKET),
            mw_session::PlayerId(7),
            1,
            pos,
        )?;
    }
    grants.grant_commands(
        mw_session::PlayerId(7),
        [mw_network::authority::CommandPerm::Give],
    );
    grants.set_admin(mw_session::PlayerId(7), true);
    let mut cfg = mw_network::authority::AuthorityConfig::new(&dir, grants);
    cfg.tick_ms = TICK_MS;
    cfg.packs = packs;
    let auth = mw_network::authority::AuthorityService::open(cfg)?;
    let server = mw_network::Server::bind("127.0.0.1:0".parse()?, mw_network::Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let client = mw_network::authority::LiveClient::new(
        server.local_addr(),
        mw_network::trust::Trust::Pinned(id.fingerprint()),
        TICKET,
    );
    tokio::spawn(server.run());
    Ok(Rig {
        _home: home,
        dir,
        blocks,
        items,
        auth,
        client,
        op: 1000.into(),
        view: Default::default(),
    })
}

struct Nobody;
impl mw_mod_combat::host::ActorLookup for Nobody {
    fn actor(&self, _: u64) -> Option<mw_mod_combat::host::ActorInfo> {
        None
    }
}

#[tokio::test]
async fn server_blast_damage_increments_hurt_seq_observed_by_client() -> Result<()> {
    let r = blast_rig().await?;
    r.join().await?;
    r.tick(5)?;
    let first = r.mobs().await?;
    assert_eq!(first.len(), 1);
    let mob_id = first[0].id;
    assert_eq!(first[0].hurt_seq, 0);

    // 先近战打 1 下：确认客户端看到 hurt_seq == 1。
    r.tick(5)?;
    r.attack(mob_id).await?;
    let after_melee = r.mobs().await?;
    let mob = after_melee.iter().find(|m| m.id == mob_id).expect("仍存活");
    assert_eq!(mob.hurt_seq, 1, "近战命中后 hurt_seq 应为 1");

    // 在敌怪旁 1 格放置炸药并用火把点燃（地面 y=8，所以整个爆炸半径都在 y=0 区块内）。
    let pos = [
        mob.pos_mm[0].div_euclid(1_000) + 1,
        9,
        mob.pos_mm[2].div_euclid(1_000),
    ];
    use anyhow::Context;
    r.give("tnt", 1).await.context("give tnt")?;
    r.give("torch", 1).await.context("give torch")?;
    r.select(0).await.context("select 0")?;
    r.cmd(AuthorityCommand::PlaceBlock {
        pos,
        block: CHARGE_BLOCK.to_owned(),
    })
    .await
    .context("place tnt")?;
    r.select(1).await.context("select 1")?;
    r.cmd(AuthorityCommand::Interact { pos })
        .await
        .context("ignite tnt")?;
    // 等待引信起爆与冲击波结算（MAX_STEPS=4、STEP_MS=50，4s 引信约需 20 次 tick）。
    let mut saw_blast_hurt = false;
    let mut last_seq = 1u16;
    for _ in 0..30 {
        r.tick(1)?;
        let list = r.mobs().await?;
        let Some(now) = list.iter().find(|m| m.id == mob_id) else {
            saw_blast_hurt = true;
            break;
        };
        last_seq = now.hurt_seq;
        if now.hurt_seq > 1 {
            saw_blast_hurt = true;
            break;
        }
    }
    assert!(
        saw_blast_hurt,
        "服务端爆炸伤害后客户端必须看到 hurt_seq 递增 (last_seq={last_seq})"
    );
    Ok(())
}
