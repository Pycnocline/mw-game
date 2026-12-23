//! 面件与直插方块窗口：应用后写进那一格，再打开能读回。

use super::*;
use mw_play::sorter_api::cover::CoverTarget;
use mw_ui::{FormChoice, FormValue};

/// 玩家旁边放一个方块。
fn place(g: &mut VoxelGame, name: &str) -> BlockPos {
    let feet = g.player().body.pos;
    let at = BlockPos::new(feet.x as i32 + 2, feet.y as i32, feet.z as i32);
    let id = g.registry().lookup(name).unwrap();
    g.set_block(at, id);
    g.frame(&FrameInput::default(), 0.016);
    at
}

fn apply(remove: bool, values: Vec<FormValue>) -> FormChoice {
    FormChoice { remove, values }
}

#[test]
fn the_push_cover_window_writes_its_face_and_can_take_it_off() {
    let mut g = game();
    let at = place(&mut g, "base:crusher");
    let mut vui = VoxelUi::new(&g).unwrap();
    let target = CoverTarget {
        pos: at,
        face: 2,
        item: "cover_push_t1".into(),
    };
    let count = |vui: &VoxelUi, key: &str| -> u32 {
        let id = vui.ui.items().id(key).unwrap();
        let inv = &vui.ui.player().inv;
        (0..inv.len())
            .filter_map(|i| inv.get(i))
            .filter(|s| s.item == id)
            .map(|s| s.count)
            .sum()
    };
    // 没有面件时应用被拒。
    vui.open_cover(&mut g, target.clone());
    let coal = vui.ui.items().id("coal").unwrap();
    let choice = apply(
        false,
        vec![
            FormValue::Choice(1),
            FormValue::Choice(0),
            FormValue::Items(vec![coal]),
        ],
    );
    let note = vui.apply_form(&mut g, choice.clone());
    assert_ne!(note, mw_ui::i18n::tr("desk.vui.sorter_applied"));
    assert!(!g.pipe_config(at).iter().any(|l| l.starts_with("cover:")));
    vui.ui.give("cover_push_t1", 1).unwrap();
    vui.open_cover(&mut g, target.clone());
    assert!(matches!(vui.ui.ui.screen, mw_ui::Screen::Form(_)));
    let note = vui.apply_form(&mut g, choice);
    assert_eq!(note, mw_ui::i18n::tr("desk.vui.sorter_applied"));
    assert_eq!(count(&vui, "cover_push_t1"), 0);
    let lines = g.pipe_config(at);
    assert!(
        lines.contains(&"cover:2:push:pull:1:coal".to_owned()),
        "{lines:?}"
    );
    vui.open_cover(&mut g, target);
    vui.apply_form(&mut g, apply(true, Vec::new()));
    assert!(!g.pipe_config(at).iter().any(|l| l.starts_with("cover:")));
    assert_eq!(count(&vui, "cover_push_t1"), 1);
}

#[test]
fn a_meter_needs_an_item_and_online_apply_becomes_a_command() {
    let mut g = game();
    let at = place(&mut g, "base:crusher");
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.local.online = true;
    let target = CoverTarget {
        pos: at,
        face: 0,
        item: "cover_meter".into(),
    };
    let coal = vui.ui.items().id("coal").unwrap();
    let values = |items| {
        vec![
            FormValue::Choice(0),
            FormValue::Choice(2),
            FormValue::Number(8),
            FormValue::Items(items),
        ]
    };
    vui.open_cover(&mut g, target.clone());
    // 联机先查现值：回来之前不开窗。
    assert!(!matches!(vui.ui.ui.screen, mw_ui::Screen::Form(_)));
    assert_eq!(vui.take_cover_query(), Some(at));
    assert_eq!(vui.take_cover_query(), None);
    assert_eq!(vui.cover_arrived(at, None), Ok(true));
    let note = vui.apply_form(&mut g, apply(false, values(Vec::new())));
    assert_eq!(note, mw_ui::i18n::tr("ui.cover.need_item"));
    assert!(vui.take_machine_cmds().is_empty());
    vui.open_cover(&mut g, target);
    assert_eq!(vui.take_cover_query(), Some(at));
    assert_eq!(vui.cover_arrived(at, None), Ok(true));
    vui.apply_form(&mut g, apply(false, values(vec![coal])));
    let cmds = vui.take_machine_cmds();
    assert_eq!(cmds.len(), 1);
    assert_eq!(cmds[0].item, "cover:0:meter:push:keep:8:coal");
    assert_eq!((cmds[0].kind, cmds[0].pos), (6, [at.x, at.y, at.z]));
}

#[test]
fn inline_blocks_open_their_own_window_and_keep_the_setting() {
    let mut g = game();
    let at = place(&mut g, "base:inline_regulator");
    assert_eq!(g.inline_device(at), Some("base:inline_regulator"));
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.open_sorter(&mut g, at);
    assert!(matches!(vui.ui.ui.screen, mw_ui::Screen::Form(_)));
    let coal = vui.ui.items().id("coal").unwrap();
    let choice = apply(
        false,
        vec![FormValue::Items(vec![coal]), FormValue::Number(5)],
    );
    let note = vui.apply_form(&mut g, choice);
    assert_eq!(note, mw_ui::i18n::tr("desk.vui.sorter_applied"));
    assert_eq!(
        g.pipe_config(at),
        ["inline:allow:coal", "inline:count:coal:5"]
    );
}

#[test]
fn online_the_window_shows_what_the_server_has_set() {
    let mut g = game();
    let at = place(&mut g, "base:crusher");
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.local.online = true;
    vui.open_cover(
        &mut g,
        CoverTarget {
            pos: at,
            face: 2,
            item: "cover_switch".into(),
        },
    );
    assert_eq!(vui.take_cover_query(), Some(at));
    // 服务端回复按线格式手写：别人把这一面设成了 9。
    let line = "cover:2:switch:9";
    let mut head = vec![b'P'];
    head.extend(1u64.to_le_bytes());
    head.extend(1u16.to_le_bytes());
    head.extend((line.len() as u16).to_le_bytes());
    head.extend(line.as_bytes());
    let mut data = b"\xffCVR".to_vec();
    data.extend((head.len() as u32).to_le_bytes());
    data.extend(head);
    assert_eq!(vui.cover_arrived(at, Some(&data)), Ok(true));
    let mw_ui::Screen::Form(form) = &vui.ui.ui.screen else {
        panic!("没有开窗");
    };
    assert!(matches!(
        form.fields(),
        [mw_ui::FormField::Number { value: 9, .. }]
    ));
}

#[test]
fn the_inline_filter_takes_rule_cards_like_a_filter_pipe() {
    let mut g = game();
    let at = place(&mut g, "base:inline_filter");
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.open_sorter(&mut g, at);
    assert!(matches!(vui.ui.ui.screen, mw_ui::Screen::List(_)));
    let rule = "white;all;name=锭".to_owned();
    let choice = mw_ui::ListChoice {
        rows: vec![Vec::new()],
        rules: vec![Some(rule.clone())],
        code: None,
    };
    vui.apply_lists(&mut g, choice);
    assert_eq!(
        g.pipe_config(at),
        ["inline:allow:".to_owned(), format!("rule:in:{rule}")]
    );
    // 手选名单盖掉规则。
    vui.open_sorter(&mut g, at);
    let coal = vui.ui.items().id("coal").unwrap();
    let choice = mw_ui::ListChoice {
        rows: vec![vec![coal]],
        rules: vec![None],
        code: None,
    };
    vui.apply_lists(&mut g, choice);
    assert_eq!(g.pipe_config(at), ["inline:allow:coal"]);
}

#[test]
fn a_push_cover_can_filter_by_rule_cards() {
    let mut g = game();
    let at = place(&mut g, "base:crusher");
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.ui.give("cover_push_t1", 1).unwrap();
    let target = CoverTarget {
        pos: at,
        face: 2,
        item: "cover_push_t1".into(),
    };
    vui.open_cover(&mut g, target.clone());
    let form = vec![
        FormValue::Choice(0),
        FormValue::Choice(1),
        FormValue::Items(Vec::new()),
    ];
    vui.apply_form(&mut g, apply(false, form));
    assert!(matches!(vui.ui.ui.screen, mw_ui::Screen::List(_)));
    let rule = "white;all;name=锭".to_owned();
    let choice = mw_ui::ListChoice {
        rows: vec![Vec::new()],
        rules: vec![Some(rule.clone())],
        code: None,
    };
    vui.apply_lists(&mut g, choice);
    let want = format!("cover:2:push:push:1:rule={rule}");
    assert!(g.pipe_config(at).contains(&want), "{:?}", g.pipe_config(at));
    // 再打开时表单记得是按规则筛的。
    vui.open_cover(&mut g, target);
    let mw_ui::Screen::Form(form) = &vui.ui.ui.screen else {
        panic!("没有开窗");
    };
    assert!(matches!(
        form.fields()[1],
        mw_ui::FormField::Choice { at: 1, .. }
    ));
}

#[test]
fn a_readout_cover_shows_the_count_where_the_player_looks() {
    let mut g = game();
    let at = place(&mut g, "base:chest");
    let coal = g.items().id("coal").unwrap();
    let chest = g.chest_at(at).unwrap();
    chest
        .write()
        .unwrap()
        .give(mw_play::ChestStack::new(coal, 40));
    let mut vui = VoxelUi::new(&g).unwrap();
    let hit = mw_player::Hit {
        cell: glam::IVec3::new(at.x, at.y, at.z),
        normal: glam::IVec3::Y,
        distance: 1.0,
    };
    let shows = |g: &mut VoxelGame| {
        let info = g.look_info(Some(hit), false).unwrap();
        info.lines.iter().any(|l| l.starts_with("读数：40 / "))
    };
    assert!(!shows(&mut g));
    vui.ui.give("cover_readout", 1).unwrap();
    vui.open_cover(
        &mut g,
        CoverTarget {
            pos: at,
            face: 2,
            item: "cover_readout".into(),
        },
    );
    vui.apply_form(&mut g, apply(false, Vec::new()));
    assert!(shows(&mut g));
}
