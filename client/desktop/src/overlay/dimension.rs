//! 叠加界面里按坐标索引的状态随活动维度切换：小地图缓存与个人路标各维度一份。
//!
//! 活动维度由宿主持有（`VoxelGame::active_dimension_slug`）。切换时先把旧维度的地图与路标
//! 写回各自的侧车文件，再读入新维度的；新维度没有文件就是空白，不会看到上一个维度的格子。
//! 文件名规则见 `persist`。

use super::{home, persist, Overlay};
use mw_ui::i18n::tr_args;

impl Overlay {
    /// 每帧一次：宿主的活动维度变了就换地图缓存与路标。
    pub(super) fn follow_dimension(&mut self, game: &mw_play::VoxelGame) {
        self.enter_dimension(game.active_dimension_slug());
    }

    /// 切到 `slug` 对应维度的地图与路标；已在该维度则什么都不做。
    pub(super) fn enter_dimension(&mut self, slug: String) {
        if slug == self.dim {
            return;
        }
        for e in self.save() {
            self.say_fail(e);
        }
        self.cache = persist::load_map(self.world.as_deref(), &slug);
        self.gfx.borrow_mut().mark_dirty();
        let leaving = std::mem::take(&mut self.waypoints);
        let was_ready = std::mem::replace(&mut self.waypoints_ready, false);
        self.parked_points.insert(
            std::mem::replace(&mut self.dim, slug.clone()),
            (leaving, was_ready),
        );
        // 停放过的维度直接取回内存里的路标（主维度的家在领地域里，不必再读）。
        if let Some((points, ready)) = self.parked_points.remove(&slug) {
            self.waypoints = points;
            self.waypoints_ready = ready;
            return;
        }
        match home::read_waypoints_in(self.world.as_deref(), &slug) {
            Ok((points, _)) => {
                self.waypoints = points;
                self.waypoints_ready = true;
            }
            Err(e) => self.say_fail(tr_args("desk.overlay.waypoints_failed", &[("err", &e)])),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NETHER: &str = "base-nether";

    fn tmp(tag: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("mw-overlay-dim-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn sidecar_names_keep_main_and_add_slug_elsewhere() {
        assert_eq!(
            persist::sidecar(&mw_play::main_dimension_slug(), "map", "bin"),
            "map.bin"
        );
        assert_eq!(
            persist::sidecar(NETHER, "map", "bin"),
            "map.base-nether.bin"
        );
        assert_eq!(
            persist::sidecar(NETHER, "waypoints", "txt"),
            "waypoints.base-nether.txt"
        );
    }

    #[test]
    fn waypoints_and_map_are_per_dimension_and_come_back() {
        let dir = tmp("swap");
        let main = mw_play::main_dimension_slug();
        let mut o = Overlay::new(Some(dir.clone()));
        o.waypoints_ready = true;
        o.waypoints.add("main-base", [1, 2, 3]);
        o.waypoints.home = Some([9, 9, 9]);

        o.enter_dimension(NETHER.to_string());
        assert_eq!(o.dim, NETHER);
        assert!(o.waypoints.list().is_empty(), "新维度看不到主维度的路标");
        assert_eq!(o.waypoints.home, None);
        assert!(o.cache.is_empty());
        o.waypoints.add("fort", [5, 6, 7]);
        o.save_waypoints();
        assert!(dir.join("waypoints.base-nether.txt").exists());

        o.enter_dimension(main.clone());
        assert_eq!(o.waypoints.home, Some([9, 9, 9]), "回主维度取回内存里的家");
        assert!(o.waypoints.find("main-base").is_some());
        assert!(o.waypoints.find("fort").is_none());

        // 重开后另一维度的路标从自己的文件读回。
        let mut fresh = Overlay::new(Some(dir.clone()));
        fresh.enter_dimension(NETHER.to_string());
        assert!(fresh.waypoints.find("fort").is_some());
        assert!(fresh.waypoints.find("main-base").is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
