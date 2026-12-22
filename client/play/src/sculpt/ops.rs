//! 体素雕刻请求分派：选区查询、变换与基础区域编辑。

use super::world::GameSculptWorld;
use super::{pos_msg, region_msg, sculpt_err, SculptRequest};
use crate::game::VoxelGame;
use crate::i18n::{tr, tr_args};
use mw_sculpt::{resolve_block, Mask, Pattern, SculptError, SculptSession};
use mw_world::{BlockPos, BlockRegistry, AIR};

impl VoxelGame {
    pub(crate) fn run_sculpt_inner(&mut self, req: SculptRequest) -> Result<String, String> {
        let mut session = std::mem::take(&mut self.sculpt);
        let res = self.dispatch_sculpt(&mut session, req);
        self.sculpt = session;
        res.map_err(sculpt_err)
    }

    fn dispatch_sculpt(
        &mut self,
        session: &mut SculptSession,
        req: SculptRequest,
    ) -> Result<String, SculptError> {
        match req {
            SculptRequest::Help => Ok(tr("play.sculpt.help")),
            SculptRequest::Pos1(at) => {
                let p = at.map_or_else(
                    || self.sculpt_player_cell(),
                    |[x, y, z]| BlockPos::new(x, y, z),
                );
                session.set_pos1(p);
                Ok(pos_msg("play.sculpt.pos1", p))
            }
            SculptRequest::Pos2(at) => {
                let p = at.map_or_else(
                    || self.sculpt_player_cell(),
                    |[x, y, z]| BlockPos::new(x, y, z),
                );
                session.set_pos2(p);
                Ok(pos_msg("play.sculpt.pos2", p))
            }
            SculptRequest::Sel => {
                session.clear_selection();
                Ok(tr("play.sculpt.cleared"))
            }
            SculptRequest::Size => {
                self.import_build_corners(session);
                let r = session.region().ok_or(SculptError::NoSelection)?;
                Ok(region_msg("play.sculpt.size", r))
            }
            SculptRequest::Distr => self.sculpt_distr(session),
            SculptRequest::Expand { amount, dir } => {
                self.import_build_corners(session);
                let d = self.sculpt_dir(dir.as_deref())?;
                Ok(region_msg(
                    "play.sculpt.expanded",
                    session.expand(amount, d)?,
                ))
            }
            SculptRequest::Contract { amount, dir } => {
                self.import_build_corners(session);
                let d = self.sculpt_dir(dir.as_deref())?;
                Ok(region_msg(
                    "play.sculpt.contracted",
                    session.contract(amount, d)?,
                ))
            }
            SculptRequest::Shift { amount, dir } => {
                self.import_build_corners(session);
                let d = self.sculpt_dir(dir.as_deref())?;
                Ok(region_msg("play.sculpt.shifted", session.shift(amount, d)?))
            }
            SculptRequest::Inset { amount, horiz } => {
                self.import_build_corners(session);
                Ok(region_msg(
                    "play.sculpt.inset",
                    session.inset(amount, horiz)?,
                ))
            }
            SculptRequest::Outset { amount, horiz } => {
                self.import_build_corners(session);
                Ok(region_msg(
                    "play.sculpt.outset",
                    session.outset(amount, horiz)?,
                ))
            }
            SculptRequest::Set { pattern } => {
                self.import_build_corners(session);
                let pat = Pattern::parse(&*self.registry, &pattern)?;
                Ok(super::summary_msg(
                    session.exec_set(&mut GameSculptWorld::new(self), &pat)?,
                ))
            }
            SculptRequest::Replace { from, to } => {
                self.import_build_corners(session);
                let mask = match from.as_deref() {
                    Some(spec) => Mask::parse(&*self.registry, spec)?,
                    None => Mask::NonAir,
                };
                let pat = Pattern::parse(&*self.registry, &to)?;
                Ok(super::summary_msg(session.exec_replace(
                    &mut GameSculptWorld::new(self),
                    &mask,
                    &pat,
                )?))
            }
            SculptRequest::Walls { pattern } => {
                self.import_build_corners(session);
                let pat = Pattern::parse(&*self.registry, &pattern)?;
                Ok(super::summary_msg(
                    session.exec_walls(&mut GameSculptWorld::new(self), &pat)?,
                ))
            }
            SculptRequest::Faces { pattern } => {
                self.import_build_corners(session);
                let pat = Pattern::parse(&*self.registry, &pattern)?;
                Ok(super::summary_msg(
                    session.exec_faces(&mut GameSculptWorld::new(self), &pat)?,
                ))
            }
            SculptRequest::Hollow { thickness, pattern } => {
                self.import_build_corners(session);
                let fill = match pattern.as_deref() {
                    Some(name) => resolve_block(&*self.registry, name).ok_or_else(|| {
                        SculptError::InvalidParam(format!("unknown block '{name}'"))
                    })?,
                    None => AIR,
                };
                Ok(super::summary_msg(session.exec_hollow(
                    &mut GameSculptWorld::new(self),
                    thickness,
                    fill,
                )?))
            }
            SculptRequest::Overlay { pattern } => {
                self.import_build_corners(session);
                let pat = Pattern::parse(&*self.registry, &pattern)?;
                Ok(super::summary_msg(
                    session.exec_overlay(&mut GameSculptWorld::new(self), &pat)?,
                ))
            }
            SculptRequest::Line { pattern } => {
                self.import_build_corners(session);
                let pat = Pattern::parse(&*self.registry, &pattern)?;
                Ok(super::summary_msg(
                    session.exec_line(&mut GameSculptWorld::new(self), &pat)?,
                ))
            }
            SculptRequest::Stack { count, dir } => {
                self.import_build_corners(session);
                let d = self.sculpt_dir(dir.as_deref())?;
                Ok(super::summary_msg(session.exec_stack(
                    &mut GameSculptWorld::new(self),
                    count,
                    d,
                )?))
            }
            SculptRequest::Move { dist, dir } => {
                self.import_build_corners(session);
                let d = self.sculpt_dir(dir.as_deref())?;
                Ok(super::summary_msg(session.exec_move(
                    &mut GameSculptWorld::new(self),
                    dist,
                    d,
                )?))
            }
            other => self.dispatch_sculpt_extra(session, other),
        }
    }

    fn sculpt_distr(&mut self, session: &mut SculptSession) -> Result<String, SculptError> {
        self.import_build_corners(session);
        let reg = self.registry.clone();
        let mut rows = session.distr(&GameSculptWorld::new(self))?;
        if rows.is_empty() {
            return Ok(tr("play.sculpt.distr_empty"));
        }
        let total: usize = rows.iter().map(|(_, c)| *c).sum();
        rows.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| block_name(&*reg, a.0).cmp(block_name(&*reg, b.0)))
        });
        let mut lines = Vec::with_capacity(rows.len() + 1);
        lines.push(tr_args(
            "play.sculpt.distr_header",
            &[("total", &total.to_string())],
        ));
        for (id, count) in rows {
            let pct = if total > 0 {
                (count as f64 * 100.0) / total as f64
            } else {
                0.0
            };
            lines.push(format!("{}: {count} ({pct:.1}%)", block_name(&*reg, id)));
        }
        Ok(lines.join("\n"))
    }

    pub(super) fn import_build_corners(&self, session: &mut SculptSession) {
        if session.region().is_none() {
            if let Some((a, b)) = self.selected() {
                session.set_pos1(a);
                session.set_pos2(b);
            }
        }
    }
}

fn block_name(reg: &dyn BlockRegistry, id: mw_world::BlockId) -> &str {
    if id == AIR {
        return "base:air";
    }
    reg.def(id).map_or("unknown", |d| d.name.as_str())
}
