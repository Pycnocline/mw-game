#![cfg(feature = "vault")]
//! 从写卡、下单到机器出货的整条链：装配订单、机器订单、读档续做和撤单。

use mw_items::Kind;
use mw_play::{disk_for, OrderState, PatternDraft, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn run(game: &mut VoxelGame, frames: usize, dt: f32) {
    for _ in 0..frames {
        game.frame(&FrameInput::default(), dt);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

fn item(g: &VoxelGame, key: &str) -> u32 {
    g.items().id(key).unwrap().0
}

/// 盘架、线缆、终端一排；装配台和供料口挂在线缆旁，供料口挨着粉碎机。
struct Rig {
    term: BlockPos,
    assembler: BlockPos,
    port: BlockPos,
    machine: BlockPos,
}

fn build(g: &mut VoxelGame) -> Rig {
    let f = g.player().body.pos;
    let base = BlockPos::new(
        f.x.floor() as i32 + 3,
        f.y.floor() as i32 + 6,
        f.z.floor() as i32,
    );
    let at = |dx: i32, dz: i32| base.offset([dx, 0, dz]);
    let rig = Rig {
        term: at(3, 0),
        assembler: at(1, 1),
        port: at(2, 1),
        machine: at(2, 2),
    };
    for (p, name) in [
        (at(0, 0), "base:vault_rack"),
        (at(1, 0), "base:vault_line_light"),
        (at(2, 0), "base:vault_line_light"),
        (rig.term, "base:vault_term"),
        (rig.assembler, "base:vault_assembler"),
        (rig.port, "base:vault_port_feed"),
        (rig.machine, "base:crusher"),
    ] {
        let b = g.registry().lookup(name).unwrap();
        assert!(g.set_block(p, b).is_some(), "区块已加载：{name}");
    }
    run(g, 5, 0.016);
    let disk = disk_for("vault_disk_2").unwrap();
    g.vault()
        .unwrap()
        .racks()
        .insert(at(0, 0), 0, disk)
        .unwrap();
    rig
}

fn stored(g: &mut VoxelGame, term: BlockPos, key: u32) -> u64 {
    g.vault_lines(
        term,
        &mw_play::VaultFilter {
            items: true,
            ..Default::default()
        },
    )
    .unwrap()
    .iter()
    .find(|l| l.key == key)
    .map_or(0, |l| l.count)
}

/// 取第一条有序配方的摆法，返回草稿和每种原料的用量。
fn shaped(g: &VoxelGame) -> (PatternDraft, Vec<(u32, u32)>, (u32, u32)) {
    for r in g.recipes().all() {
        let Kind::Shaped { w, cells, .. } = &r.kind else {
            continue;
        };
        let mut d = PatternDraft::default();
        let mut used: Vec<(u32, u32)> = Vec::new();
        for (i, c) in cells.iter().enumerate() {
            let Some(c) = c else { continue };
            d.inputs[i / w * 3 + i % w] = Some((c.0, 1));
            match used.iter_mut().find(|u| u.0 == c.0) {
                Some(u) => u.1 += 1,
                None => used.push((c.0, 1)),
            }
        }
        if let Some(out) = g.pattern_preview(&d) {
            return (d, used, out);
        }
    }
    panic!("没有有序配方");
}

#[test]
fn an_assembly_order_waits_for_materials_then_makes_the_goods() {
    let mut g = VoxelGame::open(None, 2026, cfg()).unwrap();
    run(&mut g, 300, 0.016);
    let rig = build(&mut g);
    let (draft, used, (out, per)) = shaped(&g);
    let (card, _) = g.pattern_write(rig.term, &draft, true).unwrap();
    assert!(g.pattern_insert(rig.assembler, 0, card));
    assert!(g.order_craftables(rig.term).contains(&out));

    let want = u64::from(per) * 2;
    let plan = g.order_plan(rig.term, out, want).unwrap();
    assert!(!plan.ready, "仓里没料");
    assert!(plan.rows.iter().any(|r| r.missing > 0));
    assert!(!g.order_start(rig.term, out, want));

    for &(key, n) in &used {
        assert_eq!(g.vault_put_item(rig.term, key, n * 2), n * 2);
    }
    assert!(g.order_plan(rig.term, out, want).unwrap().ready);
    assert!(g.order_start(rig.term, out, want));
    run(&mut g, 100, 0.05);
    let list = g.order_list(rig.term);
    assert_eq!(list[0].state, OrderState::Done);
    assert_eq!(stored(&mut g, rig.term, out), want);
    for &(key, _) in &used {
        assert_eq!(stored(&mut g, rig.term, key), 0);
    }
    g.order_cancel(rig.term, list[0].id);
    assert!(g.order_list(rig.term).is_empty(), "结束的订单能清掉");
}

#[test]
fn a_machine_order_feeds_collects_and_survives_reopening() {
    let d = std::env::temp_dir().join(format!("mw-play-orders-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let (rig, raw, made) = {
        let mut g = VoxelGame::open(Some(d.clone()), 2026, cfg()).unwrap();
        run(&mut g, 300, 0.016);
        let rig = build(&mut g);
        let raw = item(&g, "vault_resonite_dust");
        let made = item(&g, "vault_rcard_blank");
        let mut draft = PatternDraft {
            processing: true,
            ..PatternDraft::default()
        };
        draft.inputs[0] = Some((raw, 2));
        draft.outputs[0] = Some((made, 3));
        let (card, _) = g.pattern_write(rig.term, &draft, true).unwrap();
        assert!(g.pattern_insert(rig.port, 0, card));
        assert_eq!(g.vault_put_item(rig.term, raw, 10), 10);
        assert!(g.order_start(rig.term, made, 6));
        run(&mut g, 5, 0.05);
        let loaded = g
            .industry()
            .unwrap()
            .with_machine(rig.machine, |m| m.input.items())
            .unwrap();
        assert_eq!(loaded.iter().map(|i| i.1).sum::<u32>(), 2, "先送一批");
        assert_eq!(stored(&mut g, rig.term, raw), 6, "两批的料已扣下");
        g.save().unwrap();
        (rig, raw, made)
    };
    let mut g = VoxelGame::open(Some(d.clone()), 7, cfg()).unwrap();
    run(&mut g, 300, 0.016);
    assert_eq!(g.order_list(rig.term)[0].done, 0);
    let out = g
        .industry()
        .unwrap()
        .items()
        .id("vault_rcard_blank")
        .unwrap();
    g.industry()
        .unwrap()
        .with_machine(rig.machine, |m| m.output.insert(out.0, 3))
        .unwrap();
    run(&mut g, 5, 0.05);
    let order = g.order_list(rig.term)[0].clone();
    assert_eq!((order.done, order.total), (1, 2));
    assert_eq!(stored(&mut g, rig.term, made), 0, "成品整单做完才入库");

    // 撤单：没开的批次退料，机器里的那批再点一次放弃。
    g.order_cancel(rig.term, order.id);
    run(&mut g, 5, 0.05);
    let now = g.order_list(rig.term)[0].state;
    assert!(
        matches!(now, OrderState::Cancelled | OrderState::Cancelling),
        "{now:?}"
    );
    if now == OrderState::Cancelling {
        g.order_cancel(rig.term, order.id);
    }
    let order = &g.order_list(rig.term)[0];
    assert_eq!(order.state, OrderState::Cancelled);
    assert_eq!((order.done, order.total), (1, 2), "撤掉的批次不算做完");
    assert_eq!(stored(&mut g, rig.term, raw), 6);
    assert_eq!(stored(&mut g, rig.term, made), 3, "做出来的不丢");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn new_orders_queue_first_and_all_finish() {
    let mut g = VoxelGame::open(None, 2026, cfg()).unwrap();
    run(&mut g, 300, 0.016);
    let rig = build(&mut g);
    let (draft, used, (out, per)) = shaped(&g);
    let (card, _) = g.pattern_write(rig.term, &draft, true).unwrap();
    assert!(g.pattern_insert(rig.assembler, 0, card));
    for &(key, n) in &used {
        assert_eq!(g.vault_put_item(rig.term, key, n * 3), n * 3);
    }
    for _ in 0..3 {
        assert!(g.order_start(rig.term, out, u64::from(per)));
    }
    // 下单的那一刻还没拿到开工许可，都在排队；几刻之后依次开工。
    let states: Vec<_> = g.order_list(rig.term).iter().map(|o| o.state).collect();
    assert_eq!(states, [OrderState::Queued; 3]);
    run(&mut g, 100, 0.05);
    assert!(g
        .order_list(rig.term)
        .iter()
        .all(|o| o.state == OrderState::Done));
    assert_eq!(stored(&mut g, rig.term, out), u64::from(per) * 3);
}

#[test]
fn a_kept_stock_refills_itself_until_stopped() {
    let d = std::env::temp_dir().join(format!("mw-play-keep-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let mut g = VoxelGame::open(Some(d.clone()), 2026, cfg()).unwrap();
    run(&mut g, 300, 0.016);
    let rig = build(&mut g);
    let (draft, used, (out, per)) = shaped(&g);
    let (card, _) = g.pattern_write(rig.term, &draft, true).unwrap();
    assert!(g.pattern_insert(rig.assembler, 0, card));
    let target = u64::from(per) * 2;

    assert!(g.order_keep(rig.term, out, target));
    run(&mut g, 40, 0.05);
    let list = g.order_list(rig.term);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].state, OrderState::KeepShort, "没料时只挂着规则");

    for &(key, n) in &used {
        assert_eq!(g.vault_put_item(rig.term, key, n * 8), n * 8);
    }
    run(&mut g, 100, 0.05);
    assert_eq!(stored(&mut g, rig.term, out), target);
    assert_eq!(g.order_list(rig.term).len(), 1, "做完的自动订单当场清掉");

    // 取走一批，自己补回来。
    let took = g.vault_take_item(rig.term, out, per);
    assert_eq!(took, per);
    run(&mut g, 100, 0.05);
    assert_eq!(stored(&mut g, rig.term, out), target);

    // 同一种只有一条规则，再下一次是改目标。
    assert!(g.order_keep(rig.term, out, target + u64::from(per)));
    run(&mut g, 100, 0.05);
    assert_eq!(stored(&mut g, rig.term, out), target + u64::from(per));

    // 规则随档保存。
    g.save().unwrap();
    drop(g);
    let mut g = VoxelGame::open(Some(d.clone()), 7, cfg()).unwrap();
    run(&mut g, 300, 0.016);
    let rule = g
        .order_list(rig.term)
        .into_iter()
        .find(|o| o.state == OrderState::Keeping)
        .unwrap();
    g.order_cancel(rig.term, rule.id);
    g.vault_take_item(rig.term, out, per);
    run(&mut g, 100, 0.05);
    assert_eq!(stored(&mut g, rig.term, out), target);
    let _ = std::fs::remove_dir_all(d);
}
