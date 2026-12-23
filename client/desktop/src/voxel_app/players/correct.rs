//! 服务端改了本机位置：换到它承认的地方，把之后走的路重走一遍，再把实际走到的位置交回会话。
use mw_net::{Correction, NetSession};
use mw_play::VoxelGame;

pub(in crate::voxel_app) fn correct(game: &mut VoxelGame, session: &NetSession, c: &Correction) {
    match c.pose.aboard {
        Some(a) => game.correct_position(c.pose.feet, Some((a.space, a.feet))),
        None => session.retrace(&game.replay_walk(c.pose.feet, &c.after)),
    }
}
