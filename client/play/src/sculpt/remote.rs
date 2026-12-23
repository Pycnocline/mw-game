//! 联机的选区命令：权杖和选区框在本机记一份，改方块一律由服务端做。

use super::{SculptBrushRequest, SculptRequest};
use crate::game::VoxelGame;
use mw_world::BlockPos;

/// 联机时一条体素命令怎么办。
#[derive(Debug, PartialEq, Eq)]
pub enum RemoteSculpt {
    /// 本机就办完了，这是给玩家看的结果。
    Local(Result<String, String>),
    /// 发给服务端的命令行；`None` 表示照玩家输入的原文发。
    Send(Option<String>),
}

fn pos_line(corner: u8, p: BlockPos) -> String {
    format!("//pos{corner} {} {} {}", p.x, p.y, p.z)
}

/// `//brushat` 坐标后面的部分；关掉笔刷时为 `None`。
fn brush_args(brush: &SculptBrushRequest) -> Option<String> {
    match brush {
        SculptBrushRequest::Off => None,
        SculptBrushRequest::Sphere { pattern, radius } => {
            Some(format!("sphere {pattern} {radius}"))
        }
        SculptBrushRequest::Cyl {
            pattern,
            radius,
            height,
        } => Some(format!("cyl {pattern} {radius} {height}")),
        SculptBrushRequest::Smooth { radius, iterations } => {
            Some(format!("smooth {radius} {iterations}"))
        }
    }
}

impl VoxelGame {
    /// 联机笔刷点中 `at`。
    pub(super) fn send_sculpt_brush(&mut self, at: BlockPos) {
        if let Some(args) = self.sculpt_brush_line.as_deref() {
            let line = format!("//brushat {} {} {} {args}", at.x, at.y, at.z);
            self.push_remote_line(line);
        }
    }

    /// 分派一条联机体素命令。服务端照常核对权限。
    pub fn remote_sculpt(&mut self, req: SculptRequest) -> RemoteSculpt {
        match req {
            SculptRequest::Wand(_) => {
                self.set_sculpt_allowed(true);
                RemoteSculpt::Local(self.run_sculpt_inner(req))
            }
            // 笔刷在本机绑定，点下去时把参数和落点一起发给服务端。
            SculptRequest::Brush(ref brush) => {
                let line = brush_args(brush);
                self.set_sculpt_allowed(true);
                let done = self.run_sculpt_inner(req);
                if done.is_ok() {
                    self.sculpt_brush_line = line;
                }
                RemoteSculpt::Local(done)
            }
            SculptRequest::Pos1(_) => {
                let _ = self.run_sculpt_inner(req);
                RemoteSculpt::Send(self.sculpt.pos1().map(|p| pos_line(1, p)))
            }
            SculptRequest::Pos2(_) => {
                let _ = self.run_sculpt_inner(req);
                RemoteSculpt::Send(self.sculpt.pos2().map(|p| pos_line(2, p)))
            }
            // 只动选区的命令本机跟着做，线框才对得上。
            SculptRequest::Sel
            | SculptRequest::Expand { .. }
            | SculptRequest::Contract { .. }
            | SculptRequest::Shift { .. }
            | SculptRequest::Inset { .. }
            | SculptRequest::Outset { .. } => {
                let _ = self.run_sculpt_inner(req);
                RemoteSculpt::Send(None)
            }
            _ => RemoteSculpt::Send(None),
        }
    }

    /// 权杖点了一个角：联机时告诉服务端。
    pub(super) fn send_sculpt_pos(&mut self, corner: u8, cell: BlockPos) {
        self.push_remote_line(pos_line(corner, cell));
    }
}
