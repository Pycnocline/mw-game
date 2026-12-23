//! 联机箱子窗口：内容以服务端为准，打开前先查询，窗口开着时按需刷新。

use crate::voxel_ui::VoxelUi;
use mw_play::VoxelGame;
use mw_world::BlockPos;

impl VoxelUi {
    /// 联机局里右键箱子只登记请求，不直接开窗。
    pub fn set_online(&mut self, online: bool) {
        self.local.online = online;
    }

    /// 这一局的服务端就在本进程里，由暂停菜单决定走不走。
    pub fn set_hosted(&mut self, hosted: bool) {
        self.local.hosted = hosted;
    }

    /// 当前是不是联机局。
    #[cfg(feature = "vault")]
    pub(crate) fn is_online(&self) -> bool {
        self.local.online
    }

    /// 取走本帧右键箱子登记的坐标，宿主据此向服务端查询内容。
    pub fn take_chest_request(&mut self) -> Option<BlockPos> {
        self.local.chest_request.take()
    }

    /// 正在显示的箱子或熔炉窗口的位置。
    pub fn open_box_pos(&self) -> Option<BlockPos> {
        self.container_pos()
    }

    /// 正在显示的熔炉窗口的位置。
    pub fn open_furnace_pos(&self) -> Option<BlockPos> {
        self.furnace.filter(|_| self.ui.machine_open())
    }

    /// 服务端内容到了：装进本机同一位置的箱子或熔炉（按本机那一格是什么方块选），
    /// `open` 为真时再开窗。装不进就不开，返回错误说明。
    pub fn adopt_remote_chest(
        &mut self,
        game: &mut VoxelGame,
        pos: BlockPos,
        data: &[u8],
        open: bool,
    ) -> Result<(), String> {
        if game.is_disposal(pos) {
            let summary = if data.is_empty() {
                Default::default()
            } else {
                mw_play::disposal::DisposalSummary::decode(data).ok_or("弃置记录摘要无效")?
            };
            if open {
                self.show_disposal(pos, summary, game.is_sink(pos));
            }
        } else if game.is_furnace_block(pos) {
            game.install_remote_furnace(pos, data)?;
            if open {
                self.open_furnace(game, pos);
            }
        } else {
            let (access, data) = mw_play::LockWindow::window(data)?;
            game.install_remote_chest(pos, data)?;
            self.lock.open(pos, false, access);
            if open {
                self.open_chest(game, pos);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_player::FrameInput;
    use mw_stream::StreamConfig;
    use mw_world::BlockRegistry;

    fn game() -> VoxelGame {
        let cfg = StreamConfig {
            radius_h: 2,
            radius_v: 1,
            threads: 2,
            ..StreamConfig::default()
        };
        let mut g = VoxelGame::open(None, 2026, cfg).unwrap();
        for _ in 0..300 {
            g.frame(&FrameInput::default(), 0.016);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        g
    }

    #[test]
    fn online_right_click_waits_for_the_server_contents_before_opening() {
        let mut g = game();
        let feet = g.player().body.pos;
        let at = BlockPos::new(feet.x as i32 + 2, feet.y as i32, feet.z as i32);
        g.set_block(at, g.registry().lookup("base:chest").unwrap());
        let mut vui = VoxelUi::new(&g).unwrap();
        vui.set_online(true);
        let mut out = g.frame(&FrameInput::default(), 0.016);
        out.chest = Some(at);
        vui.open_chest_or_bench(&mut g, &mut out);
        assert!(!vui.ui.machine_open(), "内容没到，窗口不开");
        assert_eq!(vui.take_chest_request(), Some(at));
        assert_eq!(vui.take_chest_request(), None, "请求只取一次");

        // 内容装不进（这里是损坏的字节）：不开窗，错误交给宿主提示；装得进的路径由 mw-play 的测试覆盖。
        assert!(vui.adopt_remote_chest(&mut g, at, &[3, 1], true).is_err());
        assert!(!vui.ui.machine_open());
    }
}
