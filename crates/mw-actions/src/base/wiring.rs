//! `Wiring` 的实现：按操作与域分派到各操作模块。

use crate::base::{apply, brk, inv, locks, output, pickup, throw, use_block};
use crate::base::{BasePlans, BaseStages, BaseViews};
use crate::reach::{check_aim_within, terrain_sight, Sight};
use crate::table::{CONTAINERS, DROPS, PLAYER, TERRAIN};
use crate::{run, Action, HandoffKind, Outcome, Part, Request, Wiring};
use mw_runtime::action::Reject;
use mw_world::state::Aabb;
use std::marker::PhantomData;

/// 四个基础域的接线。无状态，只携带视图的生命周期。
#[derive(Clone, Copy, Debug, Default)]
pub struct BaseWiring<'a>(PhantomData<&'a ()>);

/// 用基础接线执行一次请求，等价于 `run(&BaseWiring::default(), views, req)`。
pub fn run_base(views: &BaseViews<'_>, req: &Request) -> Result<Outcome<BaseStages>, Reject> {
    run(&BaseWiring::default(), views, req)
}

impl<'a> Wiring for BaseWiring<'a> {
    type Views = BaseViews<'a>;
    type Stages = BaseStages;
    type Plans = BasePlans;

    fn guard(&self, views: &BaseViews<'a>, req: &Request) -> Result<(), Reject> {
        let (target, mode, clicked) = match req.action {
            Action::Break { pos, .. } => {
                let home = mw_mod_terrain::home(views.terrain, pos);
                if views.containers.access(home).is_some_and(|a| a.locked()) {
                    return Err(Reject::Invalid("须由所有者先取下容器锁"));
                }
                (pos, Sight::Block, pos)
            }
            Action::Container { pos, .. } => {
                if views
                    .containers
                    .access(pos)
                    .is_some_and(|a| !a.allows(req.player))
                {
                    return Err(Reject::Invalid("容器已上锁"));
                }
                (pos, Sight::Block, pos)
            }
            Action::UseBlock { pos, face, .. } => {
                let target = use_block::offset(pos, face)?;
                // 放进可替换的方块（草丛之类，射线会停在它身上）时，射线首个命中就是目标格。
                let mode = if views.terrain.replaceable(target) {
                    Sight::Block
                } else {
                    Sight::Place
                };
                (target, mode, pos)
            }
            _ => return Ok(()),
        };
        let eye = views.eye(req.player).ok_or(Reject::Missing)?;
        // 遮挡按实际形状；点中的方块和目标格自己总要能被射线碰到。
        let terrain = views.terrain;
        let aimed = [clicked, target];
        let boxes = terrain_sight(terrain, &aimed);
        let reach = views.reach(req.player);
        check_aim_within(reach, eye, target, mode, &boxes).or_else(|e| {
            // 薄方块被点中的面缩在格内，整格核对看不到它：看得见这个方块就能贴着放。
            if mode == Sight::Place && terrain.sight_boxes(clicked) != [Aabb::FULL] {
                check_aim_within(reach, eye, clicked, Sight::Block, &boxes)
            } else {
                Err(e)
            }
        })
    }

    fn check(
        &self,
        v: &BaseViews<'a>,
        req: &Request,
        domain: &'static str,
        plans: &mut BasePlans,
    ) -> Result<Part, Reject> {
        let who = req.player;
        if let Action::Container { pos, op } = req.action {
            if super::disposal::handles(op.kind) {
                return super::disposal::check(v, req, domain, pos, op, plans);
            }
        }
        match (domain, &req.action) {
            (PLAYER, Action::Break { pos, face }) => brk::check_player(v, who, *pos, *face, plans),
            (TERRAIN, Action::Break { pos, face }) => {
                brk::check_terrain(v, who, *pos, *face, plans)
            }
            (DROPS, Action::Break { pos, face }) => brk::check_drops(v, who, *pos, *face, plans),
            (CONTAINERS, Action::Break { pos, .. }) => locks::remove(v, *pos, plans),
            (CONTAINERS, Action::UseBlock { .. }) => locks::place(v, who, plans),
            (PLAYER, Action::UseBlock { hand, .. }) => {
                use_block::check_player(v, who, *hand, plans)
            }
            (
                TERRAIN,
                Action::UseBlock {
                    pos,
                    face,
                    hand,
                    look,
                },
            ) => {
                let target = use_block::offset(*pos, *face)?;
                use_block::check_terrain(v, who, target, (*hand, *face, *look), plans)
            }
            (PLAYER, Action::Palette { item, button }) => {
                inv::check_palette(v, who, *item, *button, plans)
            }
            (PLAYER, Action::Craft { dim, mode }) => inv::check_craft(v, who, (*dim, *mode), plans),
            (PLAYER, Action::Throw { from, count, .. }) => {
                throw::check_player(v, who, *from, *count, plans)
            }
            (DROPS, Action::Throw { from, count, aim }) => {
                throw::check_drops(v, who, (*from, *count, *aim), plans)
            }
            (PLAYER, Action::Pickup { drop_id }) => pickup::check_player(v, who, *drop_id, plans),
            (DROPS, Action::Pickup { drop_id }) => pickup::check_drops(v, *drop_id, plans),
            (PLAYER, Action::Inv(op)) => inv::check_inv(v, who, op, plans),
            (_, Action::Container { pos, op })
                if (locks::INSTALL..=locks::UNINSTALL).contains(&op.kind) =>
            {
                if domain == CONTAINERS {
                    locks::change(v, who, *pos, op, plans)
                } else {
                    locks::player(v, who, op.kind, plans)
                }
            }
            (CONTAINERS, Action::Container { pos, op }) => {
                inv::check_boxes(v, who, *pos, op, plans)
            }
            (PLAYER, Action::Container { pos, op }) => inv::check_transfer(v, who, *pos, op, plans),
            _ => Err(Reject::Invalid("操作表与接线不符")),
        }
    }

    fn apply(
        &self,
        views: &BaseViews<'a>,
        _req: &Request,
        domain: &'static str,
        plans: &BasePlans,
        stages: &mut BaseStages,
    ) -> Result<(), Reject> {
        apply::apply_domain(views, domain, plans, stages)
    }

    fn output(&self, req: &Request, plans: &BasePlans) -> Vec<u8> {
        output::output(req, plans)
    }

    fn handoff(&self, req: &Request, plans: &BasePlans) -> Option<HandoffKind> {
        output::handoff(req, plans)
    }
}
