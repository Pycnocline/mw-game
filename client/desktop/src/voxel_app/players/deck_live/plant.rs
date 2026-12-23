//! 环上的机器：右键放下、打开、装料，再挖走；发电机经电缆带得动粉碎机，没存盘重开后接着转。
use super::rig::Client;
use super::{run, scan, still, wait};
use mw_net::SessionCmd;
use mw_network::authority::DeckEdit;
use mw_play::MachineWindow;
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry, AIR};

const COAL: u32 = 12;

/// 留在环上转着的粉碎机。
pub(super) struct Mill {
    cell: BlockPos,
    window: BlockPos,
    /// 关服前做好的粉。
    made: u32,
}

/// 朝上的那一面。
const UP: u8 = 2;

fn count(c: &Client, item: &str) -> u32 {
    c.bag.inv.count(c.item(item))
}

fn give(pair: &mut [Client; 2], item: &str, n: u32) {
    let want = count(&pair[0], item) + n;
    let ask = format!("/give {item} {n}");
    pair[0].session.send_server_command(&ask);
    run(pair, item, 10, still, |p| count(&p[0], item) == want);
}

/// 换到快捷栏里放着 `item` 的那一格；`None` 是空着的一格。
fn hold(pair: &mut [Client; 2], item: Option<&str>) {
    let want = item.map(|name| pair[0].item(name));
    let slot = (0..9).find(|&i| pair[0].bag.inv.get(i).map(|s| s.item) == want);
    let slot = slot.expect("快捷栏里没有这一格");
    pair[0].game.player_mut().hotbar.select(slot);
    pair[0].session.send(SessionCmd::Inv {
        kind: 3,
        slot: slot as u16,
        slot2: 0,
        button: 0,
        expect_rev: 0,
    });
    run(pair, "换手", 10, still, |p| {
        p[0].bag.held().map(|s| s.item) == want
    });
}

/// 往机器里放（`kind` 为 0）或给发电机加燃料（1）。
fn load(pair: &mut [Client; 2], at: BlockPos, kind: u8, n: u32) {
    let left = count(&pair[0], "coal") - n;
    pair[0].session.send(SessionCmd::Factory {
        pos: [at.x, at.y, at.z],
        kind,
        item: "coal".into(),
        count: n,
        expect_rev: 0,
    });
    run(pair, "煤放进去", 10, still, |p| {
        count(&p[0], "coal") == left
    });
}

/// 粉碎机里没做的煤（连同在做的那块）和做好的粉。
fn held(win: &MachineWindow) -> (u32, u32) {
    let sum = |list: &[(String, u32)], name: &str| {
        let mine = list.iter().filter(|(k, _)| k.ends_with(name));
        mine.map(|(_, n)| n).sum::<u32>()
    };
    let doing = u32::from(win.progress.1 > 0);
    (
        sum(&win.inputs, "coal") + doing,
        sum(&win.outputs, "powder_coal"),
    )
}

/// 等到粉碎机里的样子满足 `done`，返回那时的内容。
///
/// 等得久是因为重开后世界时钟从上次存档接着走，追上工厂以后机器才动。
fn until(
    pair: &mut [Client; 2],
    what: &str,
    at: BlockPos,
    done: impl Fn((u32, u32)) -> bool,
) -> (u32, u32) {
    let mut last = (0, 0);
    let mut turn = 0;
    run(pair, what, 150, still, |p| {
        if turn % 30 == 0 {
            p[0].session.query_machine([at.x, at.y, at.z]);
        }
        turn += 1;
        let win = p[0].machine.take();
        let Some((pos, win)) = win.filter(|(pos, _)| *pos == at) else {
            return false;
        };
        last = held(&win);
        pos == at && done(last)
    });
    last
}

/// 低头看着 `floor` 时：在它上面放一台粉碎机，装上煤，再连机器挖走。返回那台机器的窗口坐标。
pub(super) fn place_and_dig(pair: &mut [Client; 2], space: u32, floor: BlockPos) -> BlockPos {
    give(pair, "crusher", 1);
    hold(pair, Some("crusher"));
    super::trunk::click(&mut pair[0]);
    let at = floor.offset([0, 1, 0]);
    run(pair, "两边都看到粉碎机", 10, still, |pair| {
        pair.iter().all(|c| named(c, space, at, "base:crusher"))
    });
    wait(pair, 3);
    assert!(named(&pair[1], space, at, "base:crusher"), "服务端没认");
    assert_eq!(count(&pair[0], "crusher"), 0, "没扣粉碎机");
    super::trunk::click(&mut pair[0]);
    let open = pair[0].window.expect("右键打开粉碎机");
    give(pair, "coal", COAL);
    load(pair, open, 0, COAL);
    until(pair, "煤进了粉碎机", open, |h| h == (COAL, 0));
    let dig = FrameInput {
        attack_held: true,
        ..Default::default()
    };
    run(
        pair,
        "挖走粉碎机",
        60,
        |_| dig,
        |pair| pair.iter().all(|c| c.cell(space, at) == Some(AIR)),
    );
    // 平地上的掉落物会随环转动滑走（#2895），不一定捡得到，所以只核对一共几件。
    run(pair, "机器和煤都掉出来", 10, still, |p| {
        let all = |name: &str| {
            let id = p[0].item(name).0;
            let mine = p[0].game.loose_items().filter(|d| d.item == id);
            count(&p[0], name) + mine.map(|d| d.count).sum::<u32>()
        };
        (all("coal"), all("crusher")) == (COAL, 1)
    });
    open
}

fn named(c: &Client, space: u32, at: BlockPos, name: &str) -> bool {
    let def = c.cell(space, at).and_then(|b| c.game.registry().def(b));
    def.is_some_and(|d| d.name.starts_with(name))
}

/// 抬头或低头到环面上的 `pitch`。
fn tilt(pair: &mut [Client; 2], pitch: f32) {
    let off = |c: &Client| c.game.deck_pose().unwrap().pitch - pitch;
    let turn = |c: &mut Client| FrameInput {
        mouse_delta: glam::Vec2::new(0.0, off(c) * 200.0),
        ..Default::default()
    };
    run(pair, "转到要看的角度", 20, turn, |p| {
        off(&p[0]).abs() < 0.05
    });
}

/// 三格宽、三格高、两格深的整机：一次放下整台，挖任意一格整台拆走。
pub(super) fn wide(pair: &mut [Client; 2], space: u32) {
    give(pair, "crusher_t3", 1);
    hold(pair, Some("crusher_t3"));
    let feet = pair[0].game.deck_pose().unwrap().feet;
    let down = pair[0].game.deck_pose().unwrap().pitch;
    let cells = move |c: &Client| {
        let whole = scan(c, space, feet).into_iter();
        whole.filter(|(at, b)| at.y >= 0 && *b != AIR).count()
    };
    assert_eq!(cells(&pair[0]), 0, "前面本来是空的");
    tilt(pair, -0.45);
    super::trunk::click(&mut pair[0]);
    run(pair, "两边都看到整台", 10, still, |p| {
        p.iter().all(|c| cells(c) == 18)
    });
    wait(pair, 3);
    assert_eq!(cells(&pair[1]), 18, "服务端没认");
    assert_eq!(count(&pair[0], "crusher_t3"), 0);
    let dig = FrameInput {
        attack_held: true,
        ..Default::default()
    };
    tilt(pair, -0.2);
    run(
        pair,
        "整台拆走",
        60,
        |_| dig,
        |pair| pair.iter().all(|c| cells(c) == 0),
    );
    wait(pair, 3);
    assert!(pair.iter().all(|c| cells(c) == 0), "一格也没留下");
    tilt(pair, down);
}

/// 在 `floor` 前方两格摆一台发电机、一段电缆和一台粉碎机，转起来。`open` 是 `floor` 上面那一格的窗口坐标。
/// 返回粉碎机。
pub(super) fn power_up(
    pair: &mut [Client; 2],
    space: u32,
    floor: BlockPos,
    open: BlockPos,
) -> Mill {
    let parts = ["generator", "cable_t1", "crusher"];
    let cells = [-1, 0, 1].map(|x| floor.offset([x, 1, -2]));
    for (name, at) in parts.into_iter().zip(cells) {
        // 粉碎机可能刚捡回来了一台。
        if count(&pair[0], name) == 0 {
            give(pair, name, 1);
        }
        hold(pair, Some(name));
        pair[0].session.send(SessionCmd::Deck(DeckEdit {
            space,
            pos: [at.x, at.y - 1, at.z],
            face: UP,
            put: Some((0, 0)),
        }));
        let whole = format!("base:{name}");
        run(pair, name, 10, still, |pair| {
            pair.iter().all(|c| named(c, space, at, &whole)) && count(&pair[0], name) == 0
        });
    }
    // 离接缝远，窗口坐标和格子差得一样多。
    let [source, _, top] = [-1, 0, 1].map(|x| open.offset([x, 0, -2]));
    let short = COAL.saturating_sub(count(&pair[0], "coal"));
    if short > 0 {
        give(pair, "coal", short);
    }
    load(pair, top, 0, COAL);
    until(pair, "没有燃料就不转", top, |h| h == (COAL, 0));
    give(pair, "coal", 8);
    load(pair, source, 1, 8);
    let (left, made) = until(pair, "电从电缆送到了", top, |h| h.1 >= 2);
    assert_eq!(left + made, COAL);
    hold(pair, None);
    Mill {
        cell: cells[2],
        window: top,
        made,
    }
}

/// 重开以后传送回机器旁边，机器还在、里面不多不少，接着转。
pub(super) fn still_runs(pair: &mut [Client; 2], space: u32, mill: &Mill) {
    let feet = [mill.cell.x as f32 + 0.5, 0.2, mill.cell.z as f32 + 2.5];
    let mut turn = 0;
    run(pair, "回到环上", 60, still, |p| {
        let near = |d: mw_play::DeckPose| (d.feet[0] - feet[0]).hypot(d.feet[2] - feet[2]) < 2.0;
        if p[0].game.deck_pose().is_some_and(near) {
            return true;
        }
        if turn % 120 == 0 {
            let to = p[0].game.deck_point(space, feet).unwrap();
            let ask = format!("/tp {} {} {}", to.x, to.y, to.z);
            p[0].session.send_server_command(&ask);
        }
        turn += 1;
        false
    });
    let (left, now) = until(pair, "重开后接着转", mill.window, |h| h.1 > mill.made);
    assert_eq!(left + now, COAL, "重开后内容对不上");
}
