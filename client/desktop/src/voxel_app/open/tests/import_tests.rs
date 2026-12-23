//! 旧侧车一次性导入宿主玩家记录：幂等、不改原文件、失败可重试、之后随世界同代保存。

use super::{open, temp_dir};
use crate::overlay::Overlay;
use crate::voxel_ui::VoxelUi;
use mw_ui::PackSelection;
use std::path::Path;

const VITALS: &str = "respawn 17 42 63\n11 1234";
const DIET: &str = "strict 5";

/// 造一个已有世界的旧档：只有世界，再手写三个旧侧车文件。
fn legacy_world(tag: &str) -> std::path::PathBuf {
    let dir = temp_dir(tag);
    let mut game = open(&dir, Some(PackSelection::sandbox_only()));
    let vui = VoxelUi::in_world(&game).unwrap();
    std::fs::write(dir.join("player.json"), vui.ui.snapshot()).unwrap();
    std::fs::write(dir.join("vitals.txt"), VITALS).unwrap();
    std::fs::write(dir.join("diet.txt"), DIET).unwrap();
    game.save().unwrap();
    dir
}

fn save_now(dir: &Path, edit: impl FnOnce(&mut crate::voxel_ui::VoxelUi)) {
    let mut game = open(dir, None);
    let overlay = Overlay::new(Some(dir.into()));
    overlay.load_vitals(&mut game);
    let mut vui = VoxelUi::in_world(&game).unwrap();
    edit(&mut vui);
    vui.stage(&mut game);
    game.save().unwrap();
}

#[test]
fn legacy_files_import_once_and_stay_untouched() {
    let dir = legacy_world("import-once");
    let before: Vec<_> = ["player.json", "vitals.txt", "diet.txt"]
        .map(|n| std::fs::read(dir.join(n)).unwrap())
        .into();
    // 首次打开：来自旧文件，体征与饮食与旧版一致。
    {
        let mut game = open(&dir, None);
        assert!(matches!(
            game.player_record().source,
            mw_play::RecordSource::Legacy(_)
        ));
        Overlay::new(Some(dir.clone())).load_vitals(&mut game);
        assert_eq!(game.vitals_text(), "11 1234");
        assert_eq!(game.hunger_text(), "standard 5");
    }
    save_now(&dir, |vui| {
        let stone = vui.ui.items().id("stone").unwrap();
        vui.ui
            .with_survival(|s| s.give_all([mw_items::ItemStack::new(stone, 4)]));
    });
    // 保存后以状态域为准；旧文件原样保留，后来改动旧文件也不会再被导入。
    std::fs::write(dir.join("vitals.txt"), "1 1").unwrap();
    std::fs::write(dir.join("diet.txt"), "standard 0").unwrap();
    let mut game = open(&dir, None);
    assert_eq!(game.player_record().source, mw_play::RecordSource::Domain);
    Overlay::new(Some(dir.clone())).load_vitals(&mut game);
    assert_eq!(game.vitals_text(), "11 1234");
    assert_eq!(game.hunger_text(), "standard 5");
    let vui = VoxelUi::in_world(&game).unwrap();
    let stone = vui.ui.items().id("stone").unwrap();
    assert_eq!(vui.ui.player().inv.count(stone), 4);
    assert_eq!(std::fs::read(dir.join("player.json")).unwrap(), before[0]);
    drop((game, vui));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn unreadable_sidecar_refuses_open_and_a_retry_imports() {
    let dir = legacy_world("import-retry");
    std::fs::remove_file(dir.join("diet.txt")).unwrap();
    std::fs::create_dir(dir.join("diet.txt")).unwrap();
    let view = || open_with_error(&dir);
    assert!(view().is_err(), "diet.txt 读不了时必须拒开");
    assert_eq!(
        std::fs::read_to_string(dir.join("vitals.txt")).unwrap(),
        VITALS
    );
    std::fs::remove_dir(dir.join("diet.txt")).unwrap();
    std::fs::write(dir.join("diet.txt"), DIET).unwrap();
    let game = open(&dir, None);
    assert!(matches!(
        game.player_record().source,
        mw_play::RecordSource::Legacy(_)
    ));
    drop(game);
    std::fs::remove_dir_all(dir).unwrap();
}

fn open_with_error(dir: &Path) -> Result<(), String> {
    use mw_play::{ThreadBudget, WorldProfile};
    let view = mw_stream::StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 1,
        ..Default::default()
    };
    let budget = ThreadBudget {
        sim: 1,
        chunks: 1,
        reserved: 1,
    };
    crate::voxel_app::open::open_game(
        &Default::default(),
        Some(dir.into()),
        2026,
        view,
        WorldProfile::stable(),
        None,
        budget,
        None,
    )
    .map(drop)
}

#[test]
fn corrupt_legacy_player_is_quarantined_and_the_world_keeps_vitals() {
    let dir = legacy_world("import-corrupt");
    std::fs::write(dir.join("player.json"), "{broken").unwrap();
    let game = open(&dir, None);
    let mut vui = VoxelUi::in_world(&game).unwrap();
    assert!(vui.take_notices()[0].contains("player.json.corrupt"));
    assert_eq!(
        std::fs::read(dir.join("player.json.corrupt")).unwrap(),
        b"{broken"
    );
    drop((game, vui));
    std::fs::remove_dir_all(dir).unwrap();
}
