//! 载具联机测试的场地：一块石头平地、一辆小车和一个客户端。
#![allow(dead_code)]
mod bag;
mod save;

#[allow(unused_imports)]
pub use bag::{gather, held, loose, slot_of};
#[allow(unused_imports)]
pub use save::{blocks, blocks_with_machines, car, make_save, make_save_with, write_save};

use super::support::death::Up;
use super::support::life::{start_with, A};
use anyhow::{Context, Result};
use mw_fleet::{Controls, DeckEdit};
use mw_network::{
    authority::{
        hash_ticket, Aboard, AuthorityCommand, AuthorityConfig, AuthorityGrants, CommandPerm,
        HelmAsk, PlayerMove, PlayerPose, VehicleAsk, VehicleFrame, VehicleView,
    },
    identity::Identity,
    Mode,
};
use mw_runtime::PackManifest;
use mw_save::{ChunkStore, DirStore};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockRegistry, ChunkPos};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

/// 报按键用的步号。
static STEP: AtomicU64 = AtomicU64::new(1);

/// 地面所在的高度。
pub const FLOOR: i32 = 4;
/// 核心放在哪。
pub const CORE: [i32; 3] = [8, 7, 9];

pub fn chunks() -> Vec<ChunkPos> {
    let row = |(y, z)| (-1..=1).map(move |x| ChunkPos::new(x, y, z));
    let low = (-4..=1).map(|z| (0, z));
    let high = (1..=2).flat_map(|y| (-1..=1).map(move |z| (y, z)));
    low.chain(high).flat_map(row).collect()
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
        let c = self.up.client.vehicles();
        let frame = c.fetch(Mode::Tcp, &VehicleAsk::default()).await?;
        if let (Some(controls), Some(key)) = (controls, frame.driving) {
            // 步号只管往上数，早就过去的在下一步生效。
            let upto = STEP.fetch_add(1, Ordering::Relaxed);
            let turns = vec![(upto, controls)];
            c.steer(Mode::Tcp, &HelmAsk { key, upto, turns }).await?;
        }
        Ok(frame)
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
