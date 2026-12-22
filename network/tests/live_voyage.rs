//! 联机远行：舱不全时不动，搭好后右键起航扣燃料、到远外域，右键返航信标回本土。

use anyhow::Result;
use mw_network::Mode;
use mw_session::OpId;

#[allow(dead_code)]
mod voyage_support;
use voyage_support::*;

#[tokio::test]
async fn a_capsule_launches_on_the_server_and_the_beacon_brings_the_player_back() -> Result<()> {
    let Rig { c, home: _home, .. } = rig(false).await?;
    let start = join(&c).await?;
    c.submit_server_command(Mode::Tcp, OpId(1), "/give coke 100")
        .await?;

    assert!(!right_click(&c, 2, BARE).await, "光有控制台不起航");
    assert_eq!(count(&c, "coke").await?, 100);
    assert!(right_click(&c, 5, AT).await, "搭好就起航");

    let away = join(&c).await?;
    assert_eq!(count(&c, "coke").await?, 20, "往返 160 份，焦炭每个 2 份");
    // 信标立在落点右边两格，高度随地形。
    let beacon_y = away[1].floor() as i32;
    let mut back = false;
    for (op, dy) in (10..).zip([0, -1, 1, -2, 2, -3, 3]) {
        if right_click(&c, op, [2, beacon_y + dy, 0]).await {
            back = true;
            break;
        }
    }
    assert!(back, "右键信标返航，落点 {away:?}");
    let home_again = join(&c).await?;
    assert_eq!(home_again, start);
    Ok(())
}
