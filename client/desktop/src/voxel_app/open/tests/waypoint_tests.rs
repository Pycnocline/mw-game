//! 路标域随世界存档：改动经 `flush_waypoints` 提交成一代，重开后读回，各维度分开，没改动不写。

use super::{open, temp_dir};
use crate::overlay::Overlay;
use mw_ui::PackSelection;

#[test]
fn waypoints_survive_a_reopen_per_dimension_and_clean_state_writes_nothing() {
    let dir = temp_dir("waypoints");
    let main = mw_play::main_dimension_slug();
    {
        let mut game = open(&dir, Some(PackSelection::sandbox_only()));
        let mut overlay = Overlay::new(Some(dir.clone()));
        overlay.load_home(&mut game);
        assert!(overlay.flush_waypoints(&mut game).is_none());
        overlay.waypoints.add("矿洞", [1, 2, 3]).unwrap();
        overlay.waypoints.enter("base-nether");
        overlay.waypoints.add("堡垒", [4, 5, 6]).unwrap();
        overlay.waypoints.set_home([7, 8, 9]).unwrap();
        assert!(overlay.flush_waypoints(&mut game).is_none());
        game.save().unwrap();
    }
    let mut game = open(&dir, None);
    let mut overlay = Overlay::new(Some(dir.clone()));
    {}
    overlay.load_home(&mut game);
    assert_eq!(overlay.waypoints.dim(), main);
    assert_eq!(overlay.waypoints.find("矿洞").unwrap().pos, [1, 2, 3]);
    assert!(overlay.waypoints.find("堡垒").is_none());
    overlay.waypoints.enter("base-nether");
    assert_eq!(overlay.waypoints.find("堡垒").unwrap().pos, [4, 5, 6]);
    assert_eq!(overlay.waypoints.home, Some([7, 8, 9]));
    let gen = game.with_save_store(|s| s.generation()).unwrap();
    assert!(overlay.flush_waypoints(&mut game).is_none());
    assert_eq!(game.with_save_store(|s| s.generation()).unwrap(), gen);
    // Windows 不允许删掉还开着的存档文件：先关游戏，清理临时目录失败不算测试失败。
    drop(game);
    let _ = std::fs::remove_dir_all(dir);
}
