//! 权威挖掘、放置与拾取：触达、工具、库存、抢拾与同号重放，双传输一致。

mod rig;

use anyhow::Result;
use mw_network::{
    authority::{AuthorityCommand, CommandOutcome},
    Mode,
};
use mw_session::OpId;
use mw_world::BlockId;
use rig::{give, rig, POS, SAND, STONE};

fn dig(pos: [i32; 3], rev: u64) -> AuthorityCommand {
    AuthorityCommand::Break {
        pos,
        face: 2,
        expect_chunk_rev: rev,
    }
}

#[tokio::test]
async fn break_checks_reach_tool_and_revision_then_drops_exactly_once() -> Result<()> {
    let r = rig().await?;
    let far = dig([12, 1, 0], 0);
    assert!(r.a.submit_command(Mode::Quic, OpId(1), &far).await.is_err());
    assert_eq!(
        r.a.query_command(Mode::Tcp, OpId(1), &far).await?,
        CommandOutcome::NotExecuted
    );
    assert_eq!(r.block((12, 1, 0)).await?, SAND);
    let (_, bare) =
        r.a.submit_command(Mode::Tcp, OpId(2), &dig([1, 1, 2], 0))
            .await?;
    assert_eq!(bare.placements, 1);
    assert_eq!(r.block((1, 1, 2)).await?, BlockId(0));
    assert_eq!(r.count(7, "cobble")?, 0);
    assert!(r
        .a
        .submit_command(Mode::Tcp, OpId(3), &dig([2, 1, 0], 999))
        .await
        .is_err());
    assert_eq!(r.block((2, 1, 0)).await?, SAND);
    let (_, first) =
        r.a.submit_command(Mode::Quic, OpId(4), &dig([2, 1, 0], 0))
            .await?;
    assert_eq!(first.chunk, POS);
    assert_eq!(first.placements, 2);
    let (_, again) =
        r.a.submit_command(Mode::Tcp, OpId(4), &dig([2, 1, 0], 0))
            .await?;
    assert_eq!(again, first);
    assert_eq!(r.block((2, 1, 0)).await?, BlockId(0));
    assert_eq!(r.count(7, "base:sand")?, 0, "生存挖掘不直接进背包");
    r.expect_drop("base:sand", 1, [2500, 1500, 500]).await?;
    assert!(r
        .a
        .submit_command(Mode::Tcp, OpId(5), &dig([2, 1, 0], 0))
        .await
        .is_err());
    assert_eq!(r.count(7, "base:sand")?, 0);
    give(&r.a, 1, "wooden_pick", 1).await?;
    let sel = AuthorityCommand::Inv {
        kind: 3,
        slot: 0,
        slot2: 0,
        button: 0,
        expect_rev: 0,
    };
    r.a.submit_command(Mode::Tcp, OpId(60), &sel).await?;
    let (_, stone) =
        r.a.submit_command(Mode::Tcp, OpId(6), &dig([0, 1, 2], 0))
            .await?;
    assert_eq!(stone.placements, 3);
    assert_eq!(r.block((0, 1, 2)).await?, BlockId(0));
    assert_eq!((r.count(7, "cobble")?, r.count(7, "base:sand")?), (0, 0));
    r.expect_drop("base:cobble", 1, [500, 1500, 2500]).await?;
    Ok(())
}

fn place(at: [i32; 3]) -> AuthorityCommand {
    AuthorityCommand::PlaceBlock {
        pos: at,
        block: "base:stone".into(),
    }
}

#[tokio::test]
async fn place_needs_stock_and_costs_exactly_one() -> Result<()> {
    let r = rig().await?;
    assert!(r
        .a
        .submit_command(Mode::Quic, OpId(1), &place([1, 1, 1]))
        .await
        .is_err());
    assert_eq!(r.block((1, 1, 1)).await?, BlockId(0));
    assert_eq!(r.auth.placements()?, 0);
    give(&r.a, 1, "stone", 2).await?;
    assert!(r
        .a
        .submit_command(Mode::Tcp, OpId(2), &place([14, 1, 14]))
        .await
        .is_err());
    let (_, done) =
        r.a.submit_command(Mode::Tcp, OpId(3), &place([1, 1, 1]))
            .await?;
    assert_eq!(done.placements, 1);
    let (_, again) =
        r.a.submit_command(Mode::Quic, OpId(3), &place([1, 1, 1]))
            .await?;
    assert_eq!(again, done);
    assert_eq!(r.block((1, 1, 1)).await?, STONE);
    assert_eq!(r.count(7, "base:stone")?, 1);
    r.a.submit_command(Mode::Tcp, OpId(4), &place([0, 1, 1]))
        .await?;
    assert!(r
        .a
        .submit_command(Mode::Tcp, OpId(5), &place([0, 1, 2]))
        .await
        .is_err());
    assert_eq!(r.count(7, "base:stone")?, 0);
    assert_eq!(r.auth.placements()?, 2);
    Ok(())
}

#[tokio::test]
async fn two_players_racing_for_one_pile_only_one_gets_it() -> Result<()> {
    let r = rig().await?;
    let (_, _, view) =
        r.a.fetch_scene(Mode::Tcp, OpId(901), POS, None, &r.blocks, None)
            .await?;
    let pile = view.drops().next().expect("one pile").id;
    let take = AuthorityCommand::Pickup {
        drop_id: pile,
        expect_drop_rev: 0,
    };
    let (ra, rb) = tokio::join!(
        r.a.submit_command(Mode::Quic, OpId(1), &take),
        r.b.submit_command(Mode::Tcp, OpId(1), &take)
    );
    assert_eq!(ra.is_ok() as u8 + rb.is_ok() as u8, 1, "{ra:?} {rb:?}");
    let (winner, loser, won) = match (ra, rb) {
        (Ok((_, receipt)), _) => ((&r.a, 7), (&r.b, 8), receipt),
        (_, Ok((_, receipt))) => ((&r.b, 8), (&r.a, 7), receipt),
        _ => unreachable!(),
    };
    assert_eq!(won.chunk, POS, "回执给出掉落所在区块");
    assert_eq!(
        r.count(7, "base:iron_ore")? + r.count(8, "base:iron_ore")?,
        5
    );
    assert_eq!(r.count(winner.1, "base:iron_ore")?, 5);
    assert_eq!(r.count(loser.1, "base:iron_ore")?, 0);
    let (_, replay) = winner.0.submit_command(Mode::Tcp, OpId(1), &take).await?;
    assert_eq!(replay, won);
    assert!(loser
        .0
        .submit_command(Mode::Quic, OpId(2), &take)
        .await
        .is_err());
    assert_eq!(r.count(winner.1, "base:iron_ore")?, 5);
    assert_eq!(r.count(loser.1, "base:iron_ore")?, 0);
    let (_, _, view) =
        r.a.fetch_scene(Mode::Quic, OpId(902), POS, None, &r.blocks, None)
            .await?;
    assert_eq!(view.drops().count(), 0, "地面上的掉落随之消失");
    Ok(())
}
