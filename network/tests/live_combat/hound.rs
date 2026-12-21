//! 联机工作犬：按单机同一骰位刷出，喂三次油脂驯服，主人走远后跟上，挨打只倒下不消失。

use super::rig::*;
use anyhow::{Context, Result};
use mw_mod_combat::host::{ActorInfo, ActorLookup, Cell, CombatHost, Ground, HOUND_KIND};
use mw_network::authority::{AuthorityCommand, PlayerMove, PlayerPose, WildActor};
use mw_network::Mode;

struct Nobody;
impl ActorLookup for Nobody {
    fn actor(&self, _: u64) -> Option<ActorInfo> {
        None
    }
}

/// 夜里的露天平地。
struct Flat;
impl Ground for Flat {
    fn cell(&self, p: [i32; 3]) -> Option<Cell> {
        Some(Cell {
            solid: p[1] == 0,
            liquid: false,
        })
    }
    fn light(&self, _: [i32; 3]) -> u8 {
        0
    }
}

fn layout(counter: u64) -> Vec<u8> {
    let mut w = mw_runtime::Writer::new();
    w.u32(1).u64(counter).u64(0).u32(0);
    w.finish()
}

/// 找一个掷出工作犬的刷怪序号，只是用来挑场景。
fn hound_counter() -> u64 {
    (0..10_000)
        .find(|&n| {
            let mut host = CombatHost::open(SEED as u64, 0, Some(&layout(n)), &Nobody)
                .unwrap()
                .0;
            host.set_stage(4);
            host.plan_spawn(5_000, 0, [0.5, 1.0, 0.5], &Flat)
                .is_some_and(|p| p.kind == HOUND_KIND)
        })
        .expect("骰序里总有工作犬")
}

async fn hound(r: &Rig) -> Result<WildActor> {
    let mut view = r.view.lock().await;
    r.client
        .fetch_wildlife(Mode::Tcp, &mut view, &chunks())
        .await?;
    let actors = view.view().map(|v| v.actors).unwrap_or_default();
    actors
        .into_iter()
        .find(|a| a.kind == HOUND_KIND)
        .context("没有工作犬")
}

struct Walker {
    lease: u64,
    sequence: u64,
    pose: PlayerPose,
}

impl Walker {
    /// 朝 `(x, z)` 走一段（每个世界刻最多六格），返回是否已在两格内。
    async fn toward(&mut self, r: &Rig, x: f32, z: f32) -> Result<bool> {
        let [px, py, pz] = self.pose.feet;
        let d = (x - px).hypot(z - pz);
        if d <= 2.0 {
            return Ok(true);
        }
        let step = (d - 1.5).min(6.0) / d;
        self.sequence += 1;
        let pose = PlayerPose {
            feet: [px + (x - px) * step, py, pz + (z - pz) * step],
            ..self.pose
        };
        let update = PlayerMove {
            lease: self.lease,
            sequence: self.sequence,
            pose: Some(pose),
        };
        self.pose = r.client.update_presence(Mode::Tcp, update).await?.1.pose;
        Ok(false)
    }
}

fn flat(p: [i32; 3]) -> (f32, f32) {
    (p[0] as f32 / 1000.0, p[2] as f32 / 1000.0)
}

#[tokio::test]
async fn a_hound_is_tamed_follows_its_owner_and_only_goes_down_when_hit() -> Result<()> {
    // 油脂在工业分片物品里，清单要带上工业线。
    let industry = ["machine", "logistics", "structure", "power", "fluidfield"];
    let mut packs: Vec<_> = mw_packs::builtin()
        .manifests()
        .into_iter()
        .filter(|m| industry.contains(&m.id))
        .collect();
    packs.extend([mw_mod_combat::MANIFEST, mw_mod_economy::MANIFEST]);
    let r = rig_packs(Some(layout(hound_counter())), packs).await?;
    let (_, spawn) = r
        .client
        .update_presence(Mode::Tcp, PlayerMove::default())
        .await?;
    let mut me = Walker {
        lease: spawn.lease,
        sequence: 0,
        pose: spawn.pose,
    };
    me.toward(&r, 0.5, 4.0).await?;
    r.tick(5)?;
    let id = hound(&r).await?.id;
    let mut near = false;
    for _ in 0..20 {
        let (x, z) = flat(hound(&r).await?.pos_mm);
        near = me.toward(&r, x, z).await?;
        if near {
            break;
        }
        r.tick(1)?;
    }
    assert!(near, "走到工作犬身边");
    let feed = AuthorityCommand::FeedHound { actor_id: id };
    // 空手喂不了。
    assert!(r.cmd(feed.clone()).await.is_err());
    r.give("fat", 4).await.context("give")?;
    r.select(0).await.context("select")?;
    for _ in 0..3 {
        r.cmd(feed.clone()).await.context("feed")?;
    }
    // 喂了三次吃掉三份，已驯服后不再收。
    assert!(r.cmd(feed.clone()).await.is_err());
    let (_, count) = r.saved()?;
    assert_eq!(count("fat"), 1);
    assert!(r.combat()?.view().later.hounds[&id].tamed());

    // 主人走开十格以上，十秒后工作犬跟到三格内。
    let start = me.pose.feet;
    let (tx, tz) = (0.5, if start[2] > 0.0 { -10.0 } else { 10.0 });
    while !me.toward(&r, tx, tz).await? {
        r.tick(1)?;
    }
    r.tick(12)?;
    let at = hound(&r).await?.pos_mm;
    let cells = |a: i32, b: f32| (a.div_euclid(1_000) - b.floor() as i32).abs();
    assert!(cells(at[0], me.pose.feet[0]).max(cells(at[2], me.pose.feet[2])) <= 3);

    let (x, z) = flat(at);
    me.toward(&r, x, z).await?;
    r.attack(id).await.context("attack")?;
    assert_eq!(hound(&r).await?.id, id, "挨打不消失");
    assert!(r.combat()?.view().later.hounds[&id].is_down(20_000));
    Ok(())
}
