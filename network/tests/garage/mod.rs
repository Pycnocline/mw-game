//! 载具联机测试的场地：一块石头平地、一辆小车和一个客户端。
#![allow(dead_code)]
use super::support::death::Up;
use super::support::life::{start_with, A};
use anyhow::{anyhow, Context, Result};
use mw_fleet::{Controls, DeckEdit};
use mw_network::{
    authority::{
        hash_ticket, Aboard, AuthorityCommand, AuthorityConfig, AuthorityGrants, CommandPerm,
        PlayerMove, PlayerPose, VehicleAsk, VehicleFrame, VehicleView,
    },
    identity::Identity,
    Mode,
};
use mw_runtime::PackManifest;
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry};
use std::collections::BTreeMap;
use std::path::Path;

/// 地面所在的高度。
pub const FLOOR: i32 = 4;
/// 核心放在哪。
pub const CORE: [i32; 3] = [8, 7, 9];

pub fn chunks() -> Vec<ChunkPos> {
    let row = |z| (-1..=1).map(move |x| ChunkPos::new(x, 0, z));
    (-4..=1).flat_map(row).collect()
}

/// 一辆朝北的小车，坐标相对核心。
pub fn car() -> BTreeMap<[i32; 3], &'static str> {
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

pub fn blocks() -> Result<Registry> {
    let mut blocks = Registry::new();
    let plain = [
        "stone",
        "planks",
        "iron_block",
        "copper_block",
        "glass",
        "chest",
        "furnace",
    ];
    for name in plain.map(|n| format!("base:{n}")) {
        blocks
            .register(BlockDef::solid(&name, 1))
            .map_err(|e| anyhow!(e))?;
    }
    mw_packs::vehicle::register_blocks(&mut blocks).map_err(|e| anyhow!(e))?;
    Ok(blocks)
}

pub fn make_save(dir: &Path) -> Result<()> {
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
pub fn planks_on_disk(dir: &Path) -> Result<usize> {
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

/// 指挥台和工程仓的物品在方块状态包里，配方要用到工业线的材料。
fn packs() -> Vec<PackManifest> {
    let wanted = [
        "machine",
        "logistics",
        "structure",
        "power",
        "fluidfield",
        "blocks",
    ];
    let all = mw_packs::builtin().manifests().into_iter();
    all.filter(|m| wanted.contains(&m.id)).collect()
}

pub struct Me {
    pub up: Up,
    lease: u64,
    sequence: u64,
    pub op: u64,
}

impl Me {
    pub async fn join(dir: &Path, id: &Identity, first_op: u64) -> Result<Self> {
        let mut grants = AuthorityGrants::new();
        for c in chunks() {
            grants.grant(hash_ticket(&A), PlayerId(7), 1, c)?;
        }
        grants.grant_commands(PlayerId(7), vec![CommandPerm::Give]);
        // 载具部件的物品来自方块包。
        let blocks = |cfg: &mut AuthorityConfig| cfg.packs = packs();
        let up = start_with(dir, id, grants, blocks).await?.0;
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

    pub async fn stand(&mut self, pose: PlayerPose) -> Result<PlayerPose> {
        self.sequence += 1;
        let input = PlayerMove {
            lease: self.lease,
            sequence: self.sequence,
            pose: Some(pose),
        };
        let (_, at) = self.up.client.update_presence(Mode::Tcp, input).await?;
        Ok(at.pose)
    }

    pub async fn send(&mut self, op: u8, id: u32, pos: [i32; 3]) -> Result<()> {
        self.op += 1;
        let cmd = AuthorityCommand::Vehicle { op, id, pos };
        self.up
            .client
            .submit_command(Mode::Tcp, OpId(self.op), &cmd)
            .await?;
        Ok(())
    }

    /// 在载具上挖（`put` 为空）或放。
    pub async fn edit(
        &mut self,
        space: u32,
        pos: [i32; 3],
        face: u8,
        put: Option<(u8, u8)>,
    ) -> Result<()> {
        self.op += 1;
        let cmd = AuthorityCommand::Deck(DeckEdit {
            space,
            pos,
            face,
            put,
        });
        self.up
            .client
            .submit_command(Mode::Tcp, OpId(self.op), &cmd)
            .await?;
        Ok(())
    }

    /// 往 `pos` 的箱子里放（`kind` 为 1）或往外拿（0）。
    pub async fn shift(&mut self, pos: [i32; 3], kind: u8, slot: u16, count: u32) -> Result<()> {
        self.op += 1;
        let cmd = AuthorityCommand::Container {
            pos,
            kind,
            slot,
            count,
            expect_rev: 0,
        };
        let op = OpId(self.op);
        self.up.client.submit_command(Mode::Tcp, op, &cmd).await?;
        Ok(())
    }

    pub async fn give(&mut self, item: &str, count: u32) -> Result<()> {
        self.op += 1;
        let (op, line) = (OpId(self.op), format!("/give {item} {count}"));
        let c = &self.up.client;
        c.submit_server_command(Mode::Tcp, op, &line).await?;
        Ok(())
    }

    pub async fn look(&self, controls: Option<Controls>) -> Result<VehicleFrame> {
        let c = &self.up.client;
        let ask = VehicleAsk {
            controls,
            ..VehicleAsk::default()
        };
        c.vehicles().fetch(Mode::Tcp, &ask).await
    }

    pub fn ticks(&self, n: usize) -> Result<()> {
        (0..n).try_for_each(|_| self.up.auth.tick())
    }

    /// 坐在驾驶位上，`way` 是油门，开 `n` 刻。
    pub async fn drive(&mut self, v: &VehicleView, way: f32, n: usize) -> Result<PlayerPose> {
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

/// 背包里还有几件这种东西。
pub async fn held(me: &Me, item: &str) -> Result<u32> {
    let (_, snap) = me.up.client.fetch_inventory(Mode::Tcp).await?;
    let mut catalog = mw_items::Catalog::default();
    mw_sandbox::append_items(&mut catalog).map_err(|e| anyhow!("{e:?}"))?;
    mw_packs::vehicle::append_items(&mut catalog).map_err(|e| anyhow!("{e:?}"))?;
    let items = catalog.build().map_err(|e| anyhow!("{e:?}"))?.0;
    let id = items.id(item).ok_or_else(|| anyhow!("item {item}"))?;
    let inv = mw_player_store::decode_inv(&items, &snap.data)?;
    let mine = inv.inv.slots().iter().flatten().filter(|s| s.item == id);
    Ok(mine.map(|s| s.count).sum())
}
