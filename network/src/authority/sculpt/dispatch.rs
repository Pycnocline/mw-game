//! 服务端雕刻命令分派：把 [`SculptOp`] 转交 `mw_sculpt::SculptSession` 并生成回执文案。

use super::op::{Brush, SculptOp};
use super::world::{ServerBlockReg, ServerSculptWorld};
use crate::authority::state::AuthorityState;
use anyhow::{anyhow, Context, Result};
use mw_sculpt::{
    resolve_block, BrushKind, Direction, EditSummary, Mask, Pattern, SculptSession,
    MAX_SMOOTH_ITERATIONS,
};
use mw_session::PlayerId;
use mw_world::{BlockPos, AIR};

pub(super) fn dispatch(
    st: &AuthorityState,
    player: PlayerId,
    session: &mut SculptSession,
    sw: &mut ServerSculptWorld<'_>,
    reg: &ServerBlockReg<'_>,
    op: SculptOp,
) -> Result<String> {
    let dir_of = |raw: Option<&str>| -> Result<Direction> {
        match raw.map(str::trim) {
            None | Some("") | Some("me") => {
                let pose = st
                    .player_pose(player)
                    .context("player pose required for relative direction")?;
                Ok(Direction::from_yaw_pitch(pose.yaw, pose.pitch))
            }
            Some(word) => {
                Direction::parse(word).ok_or_else(|| anyhow!("unknown direction '{word}'"))
            }
        }
    };
    let cell_of = || -> Result<BlockPos> {
        let p = st
            .player_position(player)
            .context("player position not available")?;
        Ok(BlockPos::new(
            p[0].floor() as i32,
            p[1].floor() as i32,
            p[2].floor() as i32,
        ))
    };
    let fmt_sum = |s: EditSummary| {
        if s.skipped_stateful > 0 {
            format!(
                "sculpt done: changed {} skipped {} / {} cells",
                s.changed, s.skipped_stateful, s.total
            )
        } else {
            format!("sculpt done: changed {} / {} cells", s.changed, s.total)
        }
    };
    let msg = match op {
        SculptOp::Help => format!(
            "sculpt: pos1/pos2/sel/size/distr/expand/contract/shift/inset/outset/set/replace/walls/faces/hollow/overlay/line/stack/move/copy/cut/paste/rotate/flip/sphere/hsphere/cyl/hcyl/pyramid/hpyramid/smooth (1-{MAX_SMOOTH_ITERATIONS})/naturalize/drain/undo/redo"
        ),
        SculptOp::Pos1(at) => {
            let p = match at {
                Some([x, y, z]) => BlockPos::new(x, y, z),
                None => cell_of()?,
            };
            session.set_pos1(p);
            format!("pos1 set to ({}, {}, {})", p.x, p.y, p.z)
        }
        SculptOp::Pos2(at) => {
            let p = match at {
                Some([x, y, z]) => BlockPos::new(x, y, z),
                None => cell_of()?,
            };
            session.set_pos2(p);
            format!("pos2 set to ({}, {}, {})", p.x, p.y, p.z)
        }
        SculptOp::Sel => {
            session.clear_selection();
            "selection cleared".to_owned()
        }
        SculptOp::Size => {
            let r = session.region().context("no selection set")?;
            let [sx, sy, sz] = r.size();
            format!("size {sx}x{sy}x{sz} ({} cells)", r.volume())
        }
        SculptOp::Distr => {
            let rows = session.distr(sw)?;
            let total: usize = rows.iter().map(|(_, c)| *c).sum();
            format!("distr: {total} cells, {} block kinds", rows.len())
        }
        SculptOp::Expand { amount, dir } => {
            let r = session.expand(amount, dir_of(dir.as_deref())?)?;
            format!("expanded to {} cells", r.volume())
        }
        SculptOp::Contract { amount, dir } => {
            let r = session.contract(amount, dir_of(dir.as_deref())?)?;
            format!("contracted to {} cells", r.volume())
        }
        SculptOp::Shift { amount, dir } => {
            let r = session.shift(amount, dir_of(dir.as_deref())?)?;
            format!("shifted ({} cells)", r.volume())
        }
        SculptOp::Inset { amount, horiz } => {
            let r = session.inset(amount, horiz)?;
            format!("inset to {} cells", r.volume())
        }
        SculptOp::Outset { amount, horiz } => {
            let r = session.outset(amount, horiz)?;
            format!("outset to {} cells", r.volume())
        }
        SculptOp::Set { pattern } => fmt_sum(session.exec_set(sw, &Pattern::parse(reg, &pattern)?)?),
        SculptOp::Replace { from, to } => {
            let mask = match from.as_deref() {
                Some(spec) => Mask::parse(reg, spec)?,
                None => Mask::NonAir,
            };
            fmt_sum(session.exec_replace(sw, &mask, &Pattern::parse(reg, &to)?)?)
        }
        SculptOp::Walls { pattern } => {
            fmt_sum(session.exec_walls(sw, &Pattern::parse(reg, &pattern)?)?)
        }
        SculptOp::Faces { pattern } => {
            fmt_sum(session.exec_faces(sw, &Pattern::parse(reg, &pattern)?)?)
        }
        SculptOp::Hollow { thickness, pattern } => {
            let fill = match pattern.as_deref() {
                Some(name) => {
                    resolve_block(reg, name).ok_or_else(|| anyhow!("unknown block '{name}'"))?
                }
                None => AIR,
            };
            fmt_sum(session.exec_hollow(sw, thickness, fill)?)
        }
        SculptOp::Overlay { pattern } => {
            fmt_sum(session.exec_overlay(sw, &Pattern::parse(reg, &pattern)?)?)
        }
        SculptOp::Line { pattern } => {
            fmt_sum(session.exec_line(sw, &Pattern::parse(reg, &pattern)?)?)
        }
        SculptOp::Stack { count, dir } => {
            fmt_sum(session.exec_stack(sw, count, dir_of(dir.as_deref())?)?)
        }
        SculptOp::Move { dist, dir } => {
            fmt_sum(session.exec_move(sw, dist, dir_of(dir.as_deref())?)?)
        }
        SculptOp::Copy => {
            let count = session.exec_copy(sw, cell_of()?)?;
            format!("copied {count} cells")
        }
        SculptOp::Cut => fmt_sum(session.exec_cut(sw, cell_of()?)?),
        SculptOp::Paste { ignore_air } => {
            fmt_sum(session.exec_paste(sw, cell_of()?, ignore_air)?)
        }
        SculptOp::Rotate { degrees } => {
            session.exec_rotate(degrees.div_euclid(90).rem_euclid(4) as u8)?;
            format!("rotated {degrees} deg")
        }
        SculptOp::Flip { dir } => {
            session.exec_flip(dir_of(dir.as_deref())?)?;
            "flipped clipboard".to_owned()
        }
        SculptOp::Sphere {
            pattern,
            radii,
            hollow,
        } => fmt_sum(session.exec_sphere(
            sw,
            cell_of()?,
            radii[0],
            radii[1],
            radii[2],
            hollow,
            &Pattern::parse(reg, &pattern)?,
        )?),
        SculptOp::Cyl {
            pattern,
            rx,
            rz,
            height,
            hollow,
        } => fmt_sum(session.exec_cyl(
            sw,
            cell_of()?,
            rx,
            rz,
            height,
            hollow,
            &Pattern::parse(reg, &pattern)?,
        )?),
        SculptOp::Pyramid {
            pattern,
            size,
            hollow,
        } => fmt_sum(session.exec_pyramid(
            sw,
            cell_of()?,
            size,
            hollow,
            &Pattern::parse(reg, &pattern)?,
        )?),
        SculptOp::Smooth { iterations } => fmt_sum(session.exec_smooth(sw, iterations)?),
        SculptOp::Naturalize => {
            let top = resolve_block(reg, "grass").context("unknown block 'grass'")?;
            let sub = resolve_block(reg, "dirt").context("unknown block 'dirt'")?;
            let deep = resolve_block(reg, "stone").context("unknown block 'stone'")?;
            fmt_sum(session.exec_naturalize(sw, top, sub, deep)?)
        }
        SculptOp::Drain { radius } => fmt_sum(session.exec_drain(sw, cell_of()?, radius)?),
        SculptOp::BrushAt { center: [x, y, z], brush } => {
            let kind = match brush {
                Brush::Sphere { pattern, radius } => BrushKind::Sphere {
                    pattern: Pattern::parse(reg, &pattern)?,
                    radius,
                },
                Brush::Cyl {
                    pattern,
                    radius,
                    height,
                } => BrushKind::Cylinder {
                    pattern: Pattern::parse(reg, &pattern)?,
                    radius,
                    height,
                },
                Brush::Smooth { radius, iterations } => BrushKind::Smooth { radius, iterations },
            };
            session.set_brush(Some(kind));
            fmt_sum(session.exec_brush(sw, BlockPos::new(x, y, z))?)
        }
        SculptOp::Undo { steps } => {
            let s = session.exec_undo(sw, steps as usize)?;
            format!("undid {steps} step(s), restored {} cells", s.changed)
        }
        SculptOp::Redo { steps } => {
            let s = session.exec_redo(sw, steps as usize)?;
            format!("redid {steps} step(s), changed {} cells", s.changed)
        }
    };
    Ok(msg)
}
