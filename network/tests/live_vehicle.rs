//! 联机载具：出发、驾驶、跟着车走、停回地上，以及崩溃重开后方块不多也不少。

use anyhow::{anyhow, Context, Result};
use mw_fleet::Controls;
use mw_network::{
    authority::{
        hash_ticket, Aboard, AuthorityCommand, AuthorityGrants, PlayerMove, PlayerPose, VehicleAsk,
        VehicleFrame, VehicleView,
    },
    identity::Identity,
    Mode,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry};
use std::collections::BTreeMap;
use std::path::Path;

#[allow(dead_code)]
mod support;
use support::death::{crash, start, Up};

const A: [u8; 32] = [77; 32];
/// 地面所在的高度。
const FLOOR: i32 = 4;
/// 核心放在哪。
const CORE: [i32; 3] = [8, 7, 9];

fn chunks() -> Vec<ChunkPos> {
    let row = |z| (-1..=1).map(move |x| ChunkPos::new(x, 0, z));
    (-4..=1).flat_map(row).collect()
}

/// 一辆朝北的小车，坐标相对核心。
fn car() -> BTreeMap<[i32; 3], &'static str> {
    let mut out = BTreeMap::new();
    for x in -1..=1 {
        for z in -3..=1 {
            out.insert([x, -1, z], "base:planks");
        }
    }
    for x in [-2, 2] {
        for z in [-3, 1] {
            out.insert([x, -1, z], "base:planks");
            out.insert([x, -2, z], "base:vehicle_wheel");
        }
    }
    out.insert([0, 0, -2], "base:vehicle_engine");
    out.insert([0, 0, 0], "base:vehicle_core");
    out
}

fn blocks() -> Result<Registry> {
    let mut blocks = Registry::new();
    for name in ["base:stone", "base:planks"] {
        blocks
            .register(BlockDef::solid(name, 1))
            .map_err(|e| anyhow!(e))?;
    }
    mw_packs::vehicle::register_blocks(&mut blocks).map_err(|e| anyhow!(e))?;
    Ok(blocks)
}

fn make_save(dir: &Path) -> Result<()> {
    let blocks = blocks()?;
    let id = |name: &str| blocks.lookup(name).context("block");
    let mut all: BTreeMap<ChunkPos, Chunk> = BTreeMap::new();
    for c in chunks() {
        let chunk = all.entry(c).or_default();
        for x in 0..16 {
            for z in 0..16 {
                chunk.set(BlockPos::new(x, FLOOR, z).local(), id("base:stone")?);
            }
        }
    }
    for (d, name) in car() {
        let p = BlockPos::new(CORE[0] + d[0], CORE[1] + d[1], CORE[2] + d[2]);
        // 座椅的正面朝着放它的人，所以朝南的那个变体开起来朝北。
        let block = match name {
            "base:vehicle_core" => blocks.variant(id(name)?, 2).context("facing")?,
            _ => id(name)?,
        };
        all.entry(p.chunk()).or_default().set(p.local(), block);
    }
    let meta = WorldMeta {
        spawn: Some([12, i64::from(FLOOR), 9]),
        records: [("items.names".into(), "base:planks".into())].into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    store.begin_batch();
    for (pos, chunk) in &all {
        store.put(*pos, chunk);
    }
    store.flush()?;
    Ok(())
}

/// 盘上还剩多少格木板。
fn planks_on_disk(dir: &Path) -> Result<usize> {
    let blocks = blocks()?;
    let plank = blocks.lookup("base:planks").context("planks")?;
    let mut store = DirStore::open_readonly(dir, &blocks)?;
    let mut n = 0;
    for pos in chunks() {
        let chunk = store.get(pos)?.context("chunk")?;
        n += chunk.iter().filter(|(_, b)| *b == plank).count();
    }
    Ok(n)
}

struct Me {
    up: Up,
    lease: u64,
    sequence: u64,
    op: u64,
}

impl Me {
    async fn join(dir: &Path, id: &Identity, first_op: u64) -> Result<Self> {
        let mut grants = AuthorityGrants::new();
        for c in chunks() {
            grants.grant(hash_ticket(&A), PlayerId(7), 1, c)?;
        }
        let up = start(dir, id, grants, A).await?;
        let ask = PlayerMove::default();
        let (_, here) = up.client.update_presence(Mode::Tcp, ask).await?;
        let mut me = Self {
            up,
            lease: here.lease,
            sequence: 0,
            op: first_op,
        };
        me.stand(here.pose).await?;
        Ok(me)
    }

    async fn stand(&mut self, pose: PlayerPose) -> Result<PlayerPose> {
        self.sequence += 1;
        let input = PlayerMove {
            lease: self.lease,
            sequence: self.sequence,
            pose: Some(pose),
        };
        let (_, at) = self.up.client.update_presence(Mode::Tcp, input).await?;
        Ok(at.pose)
    }

    async fn send(&mut self, op: u8, id: u32, pos: [i32; 3]) -> Result<()> {
        self.op += 1;
        let cmd = AuthorityCommand::Vehicle { op, id, pos };
        self.up
            .client
            .submit_command(Mode::Tcp, OpId(self.op), &cmd)
            .await?;
        Ok(())
    }

    async fn look(&self, controls: Option<Controls>) -> Result<VehicleFrame> {
        let c = &self.up.client;
        let ask = VehicleAsk {
            controls,
            ..VehicleAsk::default()
        };
        c.vehicles().fetch(Mode::Tcp, &ask).await
    }

    fn ticks(&self, n: usize) -> Result<()> {
        (0..n).try_for_each(|_| self.up.auth.tick())
    }

    /// 坐在驾驶位上，`way` 是油门，开 `n` 刻。
    async fn drive(&mut self, v: &VehicleView, way: f32, n: usize) -> Result<PlayerPose> {
        let controls = Controls {
            throttle: way,
            brake: way == 0.0,
            manned: true,
            ..Controls::default()
        };
        let mut pose = PlayerPose::default();
        for _ in 0..n {
            self.look(Some(controls)).await?;
            self.ticks(1)?;
            let core = v.core.context("core")?;
            let feet = [0, 1, 2].map(|i| core[i] as f32 + [0.5, 1.0, 0.5][i]);
            let aboard = Some(Aboard {
                space: v.key,
                feet,
                yaw: 0.0,
                pitch: 0.0,
            });
            pose = self
                .stand(PlayerPose {
                    aboard,
                    ..PlayerPose::default()
                })
                .await?;
        }
        Ok(pose)
    }
}

#[tokio::test]
async fn a_car_is_driven_parked_and_survives_a_crash() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let total = car().len();
    let planks = car().values().filter(|n| **n == "base:planks").count();

    let mut me = Me::join(&dir, &id, 1).await?;
    assert!(me.look(None).await?.vehicles.is_empty());
    // 点的不是核心：不出发，原因捎回来，只说一次。
    assert!(me.send(0, 0, [8, 6, 9]).await.is_err());
    assert!(me.look(None).await?.told.is_some());
    assert!(me.look(None).await?.told.is_none());

    me.send(0, 0, CORE).await?;
    let frame = me.look(None).await?;
    let [car] = &frame.vehicles[..] else {
        return Err(anyhow!("one vehicle, got {}", frame.vehicles.len()));
    };
    let car = car.clone();
    assert_eq!((frame.driving, car.driver), (Some(car.key), Some(7)));
    assert_eq!(car.blocks.as_ref().map(|b| b.cells.len()), Some(total));
    // 手里那份没过时，就不再带方块。
    let known = VehicleAsk {
        known: vec![(car.key, car.revision)],
        ..VehicleAsk::default()
    };
    let again = me.up.client.vehicles().fetch(Mode::Tcp, &known).await?;
    assert_eq!(again.vehicles[0].blocks, None);

    // 往北开，人跟着车走。
    let at = me.drive(&car, 1.0, 60).await?;
    let gone = me.look(None).await?.vehicles[0].pose.at;
    assert!(gone[2] < car.pose.at[2] - 6.0, "没开起来：{gone:?}");
    assert_eq!(at.aboard.map(|a| a.space), Some(car.key));
    assert!(f64::from(at.feet[2]) < car.pose.at[2] - 5.0, "人没跟上");

    // 没存过档就崩溃：方块都在车上，地上没有第二份。
    crash(me.up).await;
    let mut me = Me::join(&dir, &id, 100).await?;
    me.ticks(2)?;
    let frame = me.look(None).await?;
    assert_eq!(frame.vehicles.len(), 1, "车没回来");
    let car = frame.vehicles[0].clone();
    assert_eq!(car.blocks.as_ref().map(|b| b.cells.len()), Some(total));
    me.up.auth.save_at_boundary(&dir)?;
    assert_eq!(planks_on_disk(&dir)?, 0);

    // 停回地上再崩溃：车没了，方块都在地上。
    me.ticks(40)?;
    me.send(3, car.key, [0; 3]).await?;
    assert!(me.look(None).await?.vehicles.is_empty());
    crash(me.up).await;
    let me = Me::join(&dir, &id, 200).await?;
    me.ticks(2)?;
    assert!(me.look(None).await?.vehicles.is_empty());
    me.up.auth.save_at_boundary(&dir)?;
    assert_eq!(planks_on_disk(&dir)?, planks);
    me.up.handle.abort();
    Ok(())
}
