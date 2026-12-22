//! 标题菜单世界管理面板测试：健康徽标、重命名、复制、备份、恢复与二次确认删除。

use mw_ui::{
    Button, DrawCmd, DrawList, Key, Settings, Title, TitleAction, UiEvent, WorldEntry,
    WorldHealthBadge,
};

const SIZE: (f32, f32) = (640.0, 400.0);

fn at(list: &DrawList, label: &str) -> (f32, f32) {
    list.cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Text { x, y, text, .. } if text == label => Some((*x, *y + 6.0)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("缺少文本：{label}"))
}

fn click(t: &mut Title, label: &str) -> Vec<TitleAction> {
    let mut list = DrawList::default();
    t.draw(&mut list);
    let (x, y) = at(&list, label);
    t.event(&UiEvent::Move { x, y });
    t.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    })
}

fn type_str(t: &mut Title, s: &str) {
    for c in s.chars() {
        t.event(&UiEvent::Char(c));
    }
}

fn sample_worlds() -> Vec<WorldEntry> {
    vec![
        WorldEntry {
            slug: "alpha".into(),
            display_name: "晨曦谷".into(),
            seed: Some(7),
            health: WorldHealthBadge::Healthy,
            backup_count: 2,
            backups: vec!["b.100".into(), "b.200".into()],
        },
        WorldEntry {
            slug: "beta".into(),
            display_name: "裂隙矿场".into(),
            seed: Some(42),
            health: WorldHealthBadge::HasCorrupt(3),
            backup_count: 0,
            backups: vec![],
        },
        WorldEntry {
            slug: "gamma".into(),
            display_name: "gamma".into(),
            seed: None,
            health: WorldHealthBadge::MetaCorrupt,
            backup_count: 1,
            backups: vec!["pre-restore.300".into()],
        },
    ]
}

#[test]
fn health_badges_and_empty_state_render() {
    let mut t = Title::new(SIZE, Settings::default(), true).with_worlds(sample_worlds());
    assert!(click(&mut t, "世界管理").is_empty());
    let mut list = DrawList::default();
    t.draw(&mut list);
    let texts: Vec<_> = list.texts().map(str::to_owned).collect();
    for want in [
        "世界管理",
        "正常",
        "损坏(3)",
        "元数据损坏",
        "晨曦谷",
        "裂隙矿场",
    ] {
        assert!(texts.iter().any(|x| x == want), "缺少 {want}: {texts:?}");
    }

    t.set_worlds(vec![]);
    let mut empty_list = DrawList::default();
    t.draw(&mut empty_list);
    assert!(empty_list.texts().any(|x| x == "暂无世界存档"));
    assert!(click(&mut t, "返回").is_empty());
    assert!(click(&mut t, "继续游戏").is_empty());
}

#[test]
fn copy_backup_and_restore_pick_latest_or_selected_backup() {
    let mut t = Title::new(SIZE, Settings::default(), true).with_worlds(sample_worlds());
    click(&mut t, "世界管理");

    assert_eq!(
        click(&mut t, "复制"),
        vec![TitleAction::CopyWorld {
            slug: "alpha".into()
        }]
    );
    assert_eq!(
        click(&mut t, "备份"),
        vec![TitleAction::BackupWorld {
            slug: "alpha".into()
        }]
    );
    assert_eq!(
        click(&mut t, "恢复"),
        vec![TitleAction::RestoreBackup {
            slug: "alpha".into(),
            backup: "b.200".into()
        }]
    );

    click(&mut t, "上一份");
    assert_eq!(
        click(&mut t, "恢复"),
        vec![TitleAction::RestoreBackup {
            slug: "alpha".into(),
            backup: "b.100".into()
        }]
    );

    // 切到无备份的世界时，恢复按钮应禁用。
    click(&mut t, "裂隙矿场");
    assert!(click(&mut t, "恢复").is_empty());
}

#[test]
fn rename_supports_inline_edit_and_rejects_blank() {
    let mut t = Title::new(SIZE, Settings::default(), true).with_worlds(sample_worlds());
    click(&mut t, "世界管理");
    click(&mut t, "重命名");
    assert!(t.is_text_editing());

    for _ in 0..3 {
        t.event(&UiEvent::Key(Key::Backspace));
    }
    type_str(&mut t, "   ");
    assert!(click(&mut t, "确认重命名").is_empty());
    assert!(t.event(&UiEvent::Key(Key::Enter)).is_empty());
    assert!(t.is_text_editing());

    t.event(&UiEvent::Key(Key::Escape));
    assert!(!t.is_text_editing());

    click(&mut t, "重命名");
    for _ in 0..3 {
        t.event(&UiEvent::Key(Key::Backspace));
    }
    type_str(&mut t, "新晨曦");
    assert_eq!(
        click(&mut t, "确认重命名"),
        vec![TitleAction::RenameWorld {
            slug: "alpha".into(),
            new_name: "新晨曦".into()
        }]
    );
    assert!(!t.is_text_editing());
}

#[test]
fn delete_needs_one_click_confirmation_without_typing() {
    let mut t = Title::new(SIZE, Settings::default(), true).with_worlds(sample_worlds());
    click(&mut t, "世界管理");
    assert!(click(&mut t, "删除").is_empty());
    assert!(!t.is_text_editing());

    // 回车不会误删。
    assert!(t.event(&UiEvent::Key(Key::Enter)).is_empty());
    assert_eq!(
        click(&mut t, "确认删除"),
        vec![TitleAction::DeleteWorld {
            slug: "alpha".into(),
            confirm_slug: "alpha".into()
        }]
    );
}

#[test]
fn delete_can_be_cancelled() {
    let mut t = Title::new(SIZE, Settings::default(), true).with_worlds(sample_worlds());
    click(&mut t, "世界管理");
    click(&mut t, "删除");
    assert!(click(&mut t, "取消").is_empty());
    let mut list = DrawList::default();
    t.draw(&mut list);
    assert!(!list
        .cmds
        .iter()
        .any(|c| matches!(c, DrawCmd::Text { text, .. } if text == "确认删除")));
}

#[test]
fn open_world_follows_selection_via_button_and_enter() {
    let mut t = Title::new(SIZE, Settings::default(), true).with_worlds(sample_worlds());
    click(&mut t, "世界管理");

    assert_eq!(
        click(&mut t, "打开"),
        vec![TitleAction::OpenWorld {
            slug: "alpha".into()
        }]
    );

    // 切换选中到第二个世界，点击“打开”应产出对应标识。
    click(&mut t, "裂隙矿场");
    assert_eq!(
        click(&mut t, "打开"),
        vec![TitleAction::OpenWorld {
            slug: "beta".into()
        }]
    );

    // 元数据损坏的世界仍发出该世界的 OpenWorld，由宿主校验并提示错误。
    t.event(&UiEvent::Key(Key::Down));
    assert_eq!(
        t.event(&UiEvent::Key(Key::Enter)),
        vec![TitleAction::OpenWorld {
            slug: "gamma".into()
        }]
    );

    t.event(&UiEvent::Key(Key::Up));
    t.event(&UiEvent::Key(Key::Up));
    assert_eq!(
        t.event(&UiEvent::Key(Key::Enter)),
        vec![TitleAction::OpenWorld {
            slug: "alpha".into()
        }]
    );

    // 空列表时“打开”按钮与回车都不应产出动作。
    t.set_worlds(vec![]);
    assert!(click(&mut t, "打开").is_empty());
    assert!(t.event(&UiEvent::Key(Key::Enter)).is_empty());
}

#[test]
fn the_save_folder_button_works_with_and_without_worlds() {
    for worlds in [sample_worlds(), vec![]] {
        let mut t = Title::new(SIZE, Settings::default(), true).with_worlds(sample_worlds());
        click(&mut t, "世界管理");
        t.set_worlds(worlds);
        assert_eq!(
            click(&mut t, "打开存档文件夹"),
            vec![TitleAction::OpenSaveFolder]
        );
    }
}
