//! 本地预测的方块改动换成会话命令。

use mw_net::SessionCmd;
use mw_play::RemoteClick;

/// `block` 是改完以后这一格的方块名；带 `click` 的放置由服务端选朝向。
pub fn edit_cmd(pos: [i32; 3], block: &str, click: Option<RemoteClick>) -> SessionCmd {
    match click {
        _ if block == "base:air" => SessionCmd::BreakBlock { pos },
        // 带朝向的放置：服务端按被点的面和放置环境选楼梯、台阶、朝向方块的变体。
        Some(click) => SessionCmd::UseBlock {
            pos: click.pos,
            face: click.face,
            look: click.look,
        },
        None => SessionCmd::PlaceBlock {
            pos,
            block: block.to_owned(),
        },
    }
}
