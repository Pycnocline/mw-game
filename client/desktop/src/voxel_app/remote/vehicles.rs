//! 联机载具和机器动静在会话和游戏之间的传递。
use super::Play;
use mw_net::VehicleFrame;

impl Play {
    pub(super) fn install_vehicles(&mut self, frame: &VehicleFrame) {
        let stirred = self.game.apply_remote_vehicles(frame);
        if let Some(session) = &self.net {
            session.refresh_chunks(stirred);
        }
    }

    /// 每帧一次：把按键和手里已有的载具交给会话。
    pub(super) fn ask_vehicles(&self) {
        if let Some(session) = &self.net {
            session.ask_vehicles(self.game.vehicle_ask());
            session.steer(self.game.helm_ask());
        }
    }

    /// 到时间就问一次看得见的机器在不在转。
    #[cfg(feature = "factory")]
    pub(super) fn ask_motions(&mut self) {
        if let Some(session) = &self.net {
            if let Some(cells) = self.game.motion_ask(mw_net::MAX_MOTIONS) {
                session.ask_motions(cells);
            }
        }
    }
}
