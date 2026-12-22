//! 分拣管名单窗口：右键的出口数、应用后写进这一格、再打开能读回。

use super::*;
use mw_ui::ListChoice;

/// 一格分拣管，三面接管：入口加两个出口。
fn t_junction(g: &mut VoxelGame) -> BlockPos {
    let feet = g.player().body.pos;
    let at = BlockPos::new(feet.x as i32 + 2, feet.y as i32, feet.z as i32);
    let pipe = g.registry().lookup("base:pipe_t0").unwrap();
    let sorter = g.registry().lookup("base:pipe_sorter").unwrap();
    g.set_block(at, sorter);
    for d in [[1, 0, 0], [-1, 0, 0], [0, 0, 1]] {
        g.set_block(at.offset(d), pipe);
    }
    g.frame(&FrameInput::default(), 0.016);
    at
}

#[test]
fn the_sorter_window_writes_lists_to_the_cell_and_reads_them_back() {
    let mut g = game();
    let at = t_junction(&mut g);
    assert_eq!(g.sorter_exits(at), 2, "三面接管，减去入口剩两个出口");
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.open_sorter(&mut g, at);
    assert!(matches!(vui.ui.ui.screen, mw_ui::Screen::List(_)));
    assert!(vui.take_actions().contains(&UiAction::Opened));
    let coal = vui.ui.items().id("coal").unwrap();
    let stick = vui.ui.items().id("stick").unwrap();
    // 第一行入口过滤，之后两个出口。
    let choice = ListChoice {
        code: None,
        rules: Vec::new(),
        rows: vec![vec![coal], vec![], vec![coal, stick]],
    };
    let note = vui.apply_lists(&mut g, choice);
    assert_eq!(note, mw_ui::i18n::tr("desk.vui.sorter_applied"));
    assert_eq!(
        g.pipe_config(at),
        vec!["filter:coal".to_owned(), "list:1:coal,stick".to_owned()]
    );
    // 再打开：现有设置回到各行里，名单页画出三个已选物品加两个候选。
    vui.open_sorter(&mut g, at);
    assert!(matches!(vui.ui.ui.screen, mw_ui::Screen::List(_)));
    let mut list = mw_ui::DrawList::default();
    let data = mw_ui::Data {
        items: g.items(),
        recipes: g.recipes(),
    };
    vui.ui.ui.draw(&data, vui.ui.player(), None, &mut list);
    let icons = list
        .cmds
        .iter()
        .filter(|c| matches!(c, mw_ui::DrawCmd::Item { .. }))
        .count();
    assert_eq!(icons, 3 + 2);
}

#[test]
fn online_the_server_content_opens_the_list_page_and_apply_becomes_commands() {
    let mut g = game();
    let at = t_junction(&mut g);
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.local.online = true;
    let win = mw_play::PipeWindow {
        rev: 4,
        lines: vec!["filter:coal".into(), "list:0:stick".into()],
    };
    vui.adopt_remote_machine(&g, at, &win.encode(), true)
        .unwrap();
    assert!(matches!(vui.ui.ui.screen, mw_ui::Screen::List(_)));
    let coal = vui.ui.items().id("coal").unwrap();
    let choice = ListChoice {
        code: None,
        rules: Vec::new(),
        rows: vec![vec![coal], vec![], vec![coal]],
    };
    let note = vui.apply_lists(&mut g, choice);
    assert_eq!(note, mw_ui::i18n::tr("desk.vui.sorter_applied"));
    let cmds = vui.take_machine_cmds();
    let specs: Vec<_> = cmds.iter().map(|c| (c.kind, c.item.as_str())).collect();
    assert_eq!(
        specs,
        vec![(6, "filter:coal"), (6, "list:0:"), (6, "list:1:coal")]
    );
    assert!(cmds
        .iter()
        .all(|c| c.pos == [at.x, at.y, at.z] && c.count == 1));
    // 联机时本机工厂不动：单机路径没有写入。
    assert_eq!(g.pipe_config(at), vec!["filter:".to_owned()]);
}

#[test]
fn the_filter_pipe_window_has_one_row_and_takes_nine_items() {
    let mut g = game();
    let feet = g.player().body.pos;
    let at = BlockPos::new(feet.x as i32 + 2, feet.y as i32, feet.z as i32);
    let filter = g.registry().lookup("base:pipe_filter").unwrap();
    g.set_block(at, filter);
    g.frame(&FrameInput::default(), 0.016);
    assert!(g.is_filter_pipe(at));
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.open_sorter(&mut g, at);
    assert!(matches!(vui.ui.ui.screen, mw_ui::Screen::List(_)));
    let names = [
        "coal",
        "stick",
        "iron_dust",
        "copper_dust",
        "iron_ingot",
        "copper_ingot",
        "gear",
        "iron_plate",
        "wire",
    ];
    let ids: Vec<_> = names.iter().filter_map(|n| vui.ui.items().id(n)).collect();
    assert_eq!(ids.len(), 9, "九种物品都在物品表里");
    let note = vui.apply_lists(
        &mut g,
        ListChoice {
            rows: vec![ids],
            rules: vec![None],
            code: None,
        },
    );
    assert_eq!(note, mw_ui::i18n::tr("desk.vui.sorter_applied"));
    let line = g.pipe_config(at).remove(0);
    assert_eq!(line.matches(',').count(), 8, "九项都写进去了：{line}");
}

#[test]
fn handheld_order_opens_from_inventory_and_sends_only_one_command_to_the_bound_desk() {
    use mw_ui::{Key, UiEvent};
    let mut g = game();
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.local.online = true;
    let items = vui.ui.items();
    let blank = mw_items::ItemStack::new(items.id("route_remote_orderer").unwrap(), 1);
    let bound = items.with_entry(
        blank,
        "route.desk",
        Some(vec![12, 0, 0, 0, 65, 0, 0, 0, 255, 255, 255, 255]),
    );
    vui.ui.player_mut().inv.set(0, Some(blank));
    let mut notices = vec![];
    vui.open_orderer(&g, &mut notices);
    assert_eq!(notices.len(), 1);
    vui.ui.player_mut().inv.set(0, Some(bound));
    vui.open_orderer(&g, &mut notices);
    assert!(vui.take_machine_request().is_none());
    assert!(vui.ui.typing());
    let mw_ui::Screen::Route(s) = &mut vui.ui.ui.screen else {
        panic!("没有打开手持请求器")
    };
    for c in "coal".chars() {
        s.event(&UiEvent::Char(c));
    }
    let mut result = s.event(&UiEvent::Key(Key::Enter));
    let UiAction::ApplyRoute(choice) = result.remove(0) else {
        panic!("没有下单")
    };
    vui.apply_route(&mut g, choice);
    let cmds = vui.take_machine_cmds();
    assert_eq!(cmds.len(), 1);
    assert_eq!(cmds[0].kind, 6);
    assert_eq!(cmds[0].pos, [12, 65, -1]);
    assert_eq!(cmds[0].item, "remote:order:coal:1");
    assert_eq!(cmds[0].count, 1);
}

#[test]
fn a_rule_row_is_written_as_a_rule_and_comes_back_on_reopen() {
    let mut g = game();
    let at = t_junction(&mut g);
    let mut vui = VoxelUi::new(&g).unwrap();
    let choice = || ListChoice {
        rows: vec![vec![], vec![], vec![]],
        rules: vec![None, Some("white;all;food".into()), None],
        code: None,
    };
    vui.open_sorter(&mut g, at);
    vui.apply_lists(&mut g, choice());
    let config = g.pipe_config(at);
    assert!(
        config.contains(&"rule:0:white;all;food".to_owned()),
        "{config:?}"
    );

    // 重开后这一行显示成规则摘要。
    vui.open_sorter(&mut g, at);
    let mut list = mw_ui::DrawList::default();
    let data = mw_ui::Data {
        items: g.items(),
        recipes: g.recipes(),
    };
    vui.ui.ui.draw(&data, vui.ui.player(), None, &mut list);
    let white = mw_ui::i18n::tr("ui.rule.white");
    assert!(list.texts().any(|t| t.starts_with(&white)));
}
