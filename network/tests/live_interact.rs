//! 联机右键状态方块：开合、电路导线转向与裂纹墙凿开由服务端按权威条件裁决。期望值按规则手推。

use anyhow::{anyhow, Result};
use mw_network::{
    authority::{AuthorityCommand, CommandReceipt, LiveClient, PlayerMove, PlayerPose},
    identity::Identity,
    Mode,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::OpId;
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;

#[allow(dead_code)]
mod support;
use support::death::Up;
use support::life::{block_on_disk, grants, start_with};

const WOOD: [i32; 3] = [2, 1, 1];
const STEEL: [i32; 3] = [1, 1, 2];
/// 出生点旁一格：开着的推拉门，玩家走进门洞后关不上。
const UNDERFOOT: [i32; 3] = [0, 1, 1];
const CRACKED: [i32; 3] = [2, 2, 2];
/// 电路板标记在 (1,1,2)，第 0 行从 z=3、第 0 列从 x=2 起。
const BOARD: [i32; 3] = [1, 1, 2 + 1];
const SOURCE: [i32; 3] = [2, 1, 4];
const WIRE: [i32; 3] = [3, 1, 4];
const LAMP: [i32; 3] = [4, 1, 4];
/// 拉杆、信号线与信号灯排成一行，灯要靠电路隔着线点亮。
const LEVER: [i32; 3] = [1, 2, 1];
const SIGNAL_LAMP: [i32; 3] = [1, 2, 3];
const BELL: [i32; 3] = [2, 2, 1];

fn make_save(dir: &Path) -> Result<Registry> {
    let names = [
        "base:stone",
        "base:door_wood",
        "base:door_wood_open",
        "base:door_steel",
        "base:door_steel_open",
        "base:door_sliding",
        "base:door_sliding_open",
        "base:vault_wall_cracked",
        "base:vault_board_circuit",
        "base:vault_source",
        "base:vault_wire_straight",
        "base:vault_wire_straight_r1",
        "base:vault_lamp",
        "base:vault_lamp_lit",
        "base:lever",
        "base:lever_on",
        "base:signal_wire",
        "base:signal_lamp",
        "base:signal_lamp_on",
        "base:desk_bell",
    ];
    let mut blocks = Registry::new();
    for n in names {
        blocks
            .register(BlockDef::solid(n, 1))
            .map_err(|e| anyhow!(e))?;
    }
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        records: [("items.names".into(), "base:copper_ore".into())].into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    let mut put = |at: [i32; 3], name: &str| {
        let [x, y, z] = at.map(|c| c as u8);
        chunk.set(LocalPos::new(x, y, z), blocks.lookup(name).expect("named"));
    };
    for x in 0..16 {
        for z in 0..16 {
            put([x, 0, z], "base:stone");
        }
    }
    put(WOOD, "base:door_wood");
    put(STEEL, "base:door_steel");
    put(UNDERFOOT, "base:door_sliding_open");
    put(CRACKED, "base:vault_wall_cracked");
    put(BOARD, "base:vault_board_circuit");
    put(SOURCE, "base:vault_source");
    put(WIRE, "base:vault_wire_straight");
    put(LAMP, "base:vault_lamp");
    put([1, 1, 1], "base:stone");
    put(LEVER, "base:lever");
    put([1, 2, 2], "base:signal_wire");
    put(SIGNAL_LAMP, "base:signal_lamp");
    put(BELL, "base:desk_bell");
    store.begin_batch();
    store.put(ChunkPos::new(0, 0, 0), &chunk);
    store.flush()?;
    Ok(blocks)
}

async fn click(c: &LiveClient, op: u64, pos: [i32; 3]) -> Result<CommandReceipt> {
    let cmd = AuthorityCommand::Interact { pos };
    Ok(c.submit_command(Mode::Tcp, OpId(op), &cmd).await?.1)
}

#[tokio::test]
async fn the_server_toggles_rotates_and_chisels_only_with_its_own_conditions() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u: Up = start_with(&dir, &id, grants(false)?, |_| ()).await?.0;
    let c = &u.client;
    let on_disk = |at| block_on_disk(&dir, &blocks, at);

    // 木门徒手开一次：一次地形写入。
    let open = click(c, 2, WOOD).await?;
    assert_eq!((open.chunk, open.placements), (ChunkPos::new(0, 0, 0), 1));
    // 同号重试回原回执，门不会关回去。
    assert_eq!(click(c, 2, WOOD).await?, open);
    // 生存模式没有钥匙，钢门打不开；门洞里站着人，推拉门关不上；没有镐凿不开。
    assert!(click(c, 3, STEEL).await.is_err());
    // 走进开着的推拉门格：这一格对移动校验是可通过的。
    let (_, here) = c.update_presence(Mode::Tcp, PlayerMove::default()).await?;
    assert_eq!(here.pose.feet, [0.5, 1.0, 0.5]);
    let step = PlayerMove {
        lease: here.lease,
        sequence: 1,
        pose: Some(PlayerPose {
            feet: [0.5, 1.0, 1.4],
            ..here.pose
        }),
    };
    let (_, moved) = c.update_presence(Mode::Tcp, step).await?;
    assert_eq!(moved.pose.feet, [0.5, 1.0, 1.4]);
    assert!(click(c, 4, UNDERFOOT).await.is_err());
    assert!(click(c, 5, CRACKED).await.is_err());
    // 导线转一次：导线与谜题灯两格一起改。
    let turned = click(c, 6, WIRE).await?;
    assert_eq!(turned.placements, open.placements + 2);
    u.auth.save_at_boundary(&dir)?;
    assert_eq!(on_disk(WOOD)?, "base:door_wood_open");
    assert_eq!(on_disk(STEEL)?, "base:door_steel");
    assert_eq!(on_disk(UNDERFOOT)?, "base:door_sliding_open");
    assert_eq!(on_disk(CRACKED)?, "base:vault_wall_cracked");
    assert_eq!(on_disk(WIRE)?, "base:vault_wire_straight_r1");
    assert_eq!(on_disk(LAMP)?, "base:vault_lamp_lit");

    // 拿到木镐后凿开。
    c.submit_server_command(Mode::Tcp, OpId(7), "/give wooden_pick")
        .await?;
    click(c, 8, CRACKED).await?;
    u.auth.save_at_boundary(&dir)?;
    assert_eq!(on_disk(CRACKED)?, "base:air");

    // 拉杆只换自己一格，灯由服务端的电路在之后的刻里点亮。
    click(c, 9, LEVER).await?;
    let mut lamp = String::new();
    for _ in 0..100 {
        u.auth.tick()?;
        u.auth.save_at_boundary(&dir)?;
        lamp = on_disk(SIGNAL_LAMP)?;
        if lamp == "base:signal_lamp_on" {
            break;
        }
    }
    assert_eq!(lamp, "base:signal_lamp_on");
    assert_eq!(on_disk(LEVER)?, "base:lever_on");
    // 门铃只传铃声：回执成功，地形修订与放置数都不动。
    let before = click(c, 10, BELL).await?;
    let again = click(c, 11, BELL).await?;
    assert_eq!(
        (again.revision, again.placements),
        (before.revision, before.placements)
    );
    u.handle.abort();
    Ok(())
}
