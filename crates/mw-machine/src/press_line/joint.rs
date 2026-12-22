//! 新的一件接在已排好的线的哪一头。单机、客户端预测和服务端共用。

use super::{Next, Part, Parts, MAX_STANDS};
use mw_world::body::{home_of, turned};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry};

impl Parts {
    /// 手里拿着 `block`、对准已放好的部件（主格 `aim`）时，新的一件接在哪：
    /// 同一朝向、合得上顺序，就紧贴着那一件。接不上时为空。
    pub fn joins_at(
        &self,
        world: &dyn BlockAccess,
        aim: BlockPos,
        block: BlockId,
    ) -> Option<BlockPos> {
        let (new, turn) = self.of(block)?;
        let (mut part, facing) = self.of(world.block(aim)?)?;
        if facing != turn {
            return None;
        }
        // 顺着已经排好的往两头走，在头一个接得上的空处放下。
        for ahead in [true, false] {
            let mut pos = aim;
            for _ in 0..MAX_STANDS + 3 {
                let fits = |a: Part, b: Part| a.feeds().contains(&b);
                let near = Part::ALL.into_iter().filter(|p| {
                    if ahead {
                        fits(part, *p)
                    } else {
                        fits(*p, part)
                    }
                });
                let way = if ahead { 1 } else { -1 };
                match self.next(world, pos, turn, near.map(|p| (p, way * part.gap(p)))) {
                    Next::Is(p, next) => (part, pos) = (p, next),
                    Next::Unloaded => break,
                    Next::None => {
                        let ok = if ahead {
                            fits(part, new)
                        } else {
                            fits(new, part)
                        };
                        if ok {
                            let by = way * part.gap(new);
                            return Some(pos.offset(turned([by, 0, 0], turn)));
                        }
                        break;
                    }
                }
            }
            part = self.of(world.block(aim)?)?.0;
        }
        None
    }
}

/// 手里拿着 `held`、点在 `clicked` 这一格时，新的一件接在哪：主格和转好向的方块。
/// 拿的或点的不是线上的部件，或者接不上时为空。
pub fn joint(
    world: &dyn BlockAccess,
    reg: &dyn BlockRegistry,
    clicked: BlockPos,
    held: BlockId,
) -> Option<(BlockPos, BlockId)> {
    let parts = Parts::new(reg);
    let (part, _) = parts.of(held)?;
    let (aim, there) = home_of(world, reg, clicked)?;
    let (_, turn) = parts.of(there)?;
    let block = parts.block(part, turn)?;
    Some((parts.joins_at(world, aim, block)?, block))
}
