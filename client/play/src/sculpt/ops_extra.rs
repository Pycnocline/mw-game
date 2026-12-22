//! 体素雕刻请求分派（续）：剪贴板、几何形状、地形修饰、历史、权杖与笔刷。

use super::world::GameSculptWorld;
use super::{summary_msg, SculptBrushRequest, SculptRequest};
use crate::game::VoxelGame;
use crate::i18n::{tr, tr_args};
use mw_sculpt::{
    resolve_block, BrushKind, Direction, Pattern, SculptError, SculptSession, MAX_RADIUS,
    MAX_SMOOTH_ITERATIONS,
};
use mw_world::{BlockId, BlockRegistry};

impl VoxelGame {
    pub(super) fn dispatch_sculpt_extra(
        &mut self,
        session: &mut SculptSession,
        req: SculptRequest,
    ) -> Result<String, SculptError> {
        match req {
            SculptRequest::Copy => {
                self.import_build_corners(session);
                let anchor = self.sculpt_player_cell();
                let count = session.exec_copy(&GameSculptWorld::new(self), anchor)?;
                let [sx, sy, sz] = session.clipboard().map_or([0; 3], |c| c.size);
                Ok(clip_msg("play.sculpt.copied", count, [sx, sy, sz]))
            }
            SculptRequest::Cut => {
                self.import_build_corners(session);
                let anchor = self.sculpt_player_cell();
                let summary = session.exec_cut(&mut GameSculptWorld::new(self), anchor)?;
                let [sx, sy, sz] = session.clipboard().map_or([0; 3], |c| c.size);
                Ok(clip_msg("play.sculpt.cut", summary.changed, [sx, sy, sz]))
            }
            SculptRequest::Paste { ignore_air } => {
                let anchor = self.sculpt_player_cell();
                Ok(summary_msg(session.exec_paste(
                    &mut GameSculptWorld::new(self),
                    anchor,
                    ignore_air,
                )?))
            }
            SculptRequest::Rotate { degrees } => {
                if degrees % 90 != 0 {
                    return Err(SculptError::InvalidParam(
                        "rotation must be a multiple of 90".into(),
                    ));
                }
                let quarters = degrees.div_euclid(90).rem_euclid(4) as u8;
                session.exec_rotate(quarters)?;
                Ok(tr_args(
                    "play.sculpt.rotated",
                    &[("deg", &degrees.to_string())],
                ))
            }
            SculptRequest::Flip { dir } => {
                let d = self.sculpt_dir(dir.as_deref())?;
                session.exec_flip(d)?;
                Ok(tr_args("play.sculpt.flipped", &[("dir", dir_label(d))]))
            }
            SculptRequest::Sphere {
                pattern,
                radii,
                hollow,
            } => {
                let pat = Pattern::parse(&*self.registry, &pattern)?;
                let center = self.sculpt_player_cell();
                Ok(summary_msg(session.exec_sphere(
                    &mut GameSculptWorld::new(self),
                    center,
                    radii[0],
                    radii[1],
                    radii[2],
                    hollow,
                    &pat,
                )?))
            }
            SculptRequest::Cyl {
                pattern,
                rx,
                rz,
                height,
                hollow,
            } => {
                let pat = Pattern::parse(&*self.registry, &pattern)?;
                let center = self.sculpt_player_cell();
                Ok(summary_msg(session.exec_cyl(
                    &mut GameSculptWorld::new(self),
                    center,
                    rx,
                    rz,
                    height,
                    hollow,
                    &pat,
                )?))
            }
            SculptRequest::Pyramid {
                pattern,
                size,
                hollow,
            } => {
                let pat = Pattern::parse(&*self.registry, &pattern)?;
                let center = self.sculpt_player_cell();
                Ok(summary_msg(session.exec_pyramid(
                    &mut GameSculptWorld::new(self),
                    center,
                    size,
                    hollow,
                    &pat,
                )?))
            }
            SculptRequest::Smooth { iterations } => {
                self.import_build_corners(session);
                Ok(summary_msg(session.exec_smooth(
                    &mut GameSculptWorld::new(self),
                    iterations,
                )?))
            }
            SculptRequest::Naturalize => {
                self.import_build_corners(session);
                let top = resolve_required(&*self.registry, "grass")?;
                let sub = resolve_required(&*self.registry, "dirt")?;
                let deep = resolve_required(&*self.registry, "stone")?;
                Ok(summary_msg(session.exec_naturalize(
                    &mut GameSculptWorld::new(self),
                    top,
                    sub,
                    deep,
                )?))
            }
            SculptRequest::Drain { radius } => {
                let center = self.sculpt_player_cell();
                Ok(summary_msg(session.exec_drain(
                    &mut GameSculptWorld::new(self),
                    center,
                    radius,
                )?))
            }
            SculptRequest::Undo { steps } => {
                let s = session.exec_undo(&mut GameSculptWorld::new(self), steps as usize)?;
                Ok(tr_args(
                    "play.sculpt.undone",
                    &[
                        ("steps", &steps.to_string()),
                        ("changed", &s.changed.to_string()),
                    ],
                ))
            }
            SculptRequest::Redo { steps } => {
                let s = session.exec_redo(&mut GameSculptWorld::new(self), steps as usize)?;
                Ok(tr_args(
                    "play.sculpt.redone",
                    &[
                        ("steps", &steps.to_string()),
                        ("changed", &s.changed.to_string()),
                    ],
                ))
            }
            SculptRequest::Wand(want) => {
                let on = want.unwrap_or(!session.wand_active());
                session.set_wand(on);
                Ok(tr(if on {
                    "play.sculpt.wand_on"
                } else {
                    "play.sculpt.wand_off"
                }))
            }
            SculptRequest::Brush(brush) => self.set_brush_cmd(session, brush),
            _ => unreachable!("handled in dispatch_sculpt"),
        }
    }

    fn set_brush_cmd(
        &self,
        session: &mut SculptSession,
        brush: SculptBrushRequest,
    ) -> Result<String, SculptError> {
        let (kind, desc) = match brush {
            SculptBrushRequest::Off => {
                session.set_brush(None);
                return Ok(tr("play.sculpt.brush_off"));
            }
            SculptBrushRequest::Sphere { pattern, radius } => {
                let pat = Pattern::parse(&*self.registry, &pattern)?;
                (
                    BrushKind::Sphere {
                        pattern: pat,
                        radius,
                    },
                    format!("sphere {pattern} {radius}"),
                )
            }
            SculptBrushRequest::Cyl {
                pattern,
                radius,
                height,
            } => {
                let pat = Pattern::parse(&*self.registry, &pattern)?;
                (
                    BrushKind::Cylinder {
                        pattern: pat,
                        radius,
                        height,
                    },
                    format!("cyl {pattern} {radius} {height}"),
                )
            }
            SculptBrushRequest::Smooth { radius, iterations } => {
                if radius > MAX_RADIUS {
                    return Err(SculptError::InvalidParam(format!(
                        "smooth brush radius exceeds max {MAX_RADIUS}"
                    )));
                }
                if iterations > MAX_SMOOTH_ITERATIONS {
                    return Err(SculptError::InvalidParam(format!(
                        "smooth iterations exceed max {MAX_SMOOTH_ITERATIONS}"
                    )));
                }
                (
                    BrushKind::Smooth { radius, iterations },
                    format!("smooth {radius} {iterations}"),
                )
            }
        };
        session.set_brush(Some(kind));
        Ok(tr_args("play.sculpt.brush_set", &[("kind", &desc)]))
    }
}

fn resolve_required(reg: &dyn BlockRegistry, name: &str) -> Result<BlockId, SculptError> {
    resolve_block(reg, name)
        .ok_or_else(|| SculptError::InvalidParam(format!("unknown block '{name}'")))
}

fn clip_msg(key: &str, count: usize, [sx, sy, sz]: [u32; 3]) -> String {
    tr_args(
        key,
        &[
            ("count", &count.to_string()),
            ("sx", &sx.to_string()),
            ("sy", &sy.to_string()),
            ("sz", &sz.to_string()),
        ],
    )
}

fn dir_label(dir: Direction) -> &'static str {
    match dir {
        Direction::North => "north",
        Direction::South => "south",
        Direction::East => "east",
        Direction::West => "west",
        Direction::Up => "up",
        Direction::Down => "down",
    }
}
