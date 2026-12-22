//! 压板线：几台大件首尾相接排成一条线，机架越多一批压得越多。
//!
//! 站在正面看，从右到左是加热炉、一到三台机架、冷却段、卷取机，都朝同一边，前沿对齐，紧挨着。
//! 机架里有一台是主机架（五档压板机），窗口、进出料和用电都在它身上；它单独放也能用，一次压一份。
//! 连成线后整批压，工时和用电不变，其余各件的每一格都通到主机架。
//!
//! 这里只认“排得对不对”，不碰机器状态；单机、服务端和画面共用同一个判断。

use mw_world::body::turned;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry};

/// 主机架，也是整条线的机器。
pub const PRESS: &str = "base:press_t5";
/// 部件的方块键：加装机架、加热炉、冷却段、卷取机。
pub const PART_KEYS: [&str; 4] = ["mill_stand", "mill_furnace", "mill_cooling", "mill_coiler"];
/// 一条线最多几台机架，主机架算在内。
pub const MAX_STANDS: usize = 3;
/// 一到三台机架各自一批最多压几份（暂定）。
pub const LINE_RUNS: [u32; MAX_STANDS] = [8, 24, 64];
/// 最长的一条线从头到尾几格。
pub const MAX_LENGTH: i32 = 20 + 6 * MAX_STANDS as i32 + 12 + 18;

/// 线上的一种部件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// 主机架。
    Press,
    /// 加装机架。
    Stand,
    /// 加热炉。
    Furnace,
    /// 冷却段。
    Cooling,
    /// 卷取机。
    Coiler,
}

impl Part {
    const ALL: [Self; 5] = [
        Self::Press,
        Self::Stand,
        Self::Furnace,
        Self::Cooling,
        Self::Coiler,
    ];

    /// 沿线占几格。主格在正中偏后，前面有一半。
    pub fn length(self) -> i32 {
        match self {
            Self::Press | Self::Stand => 6,
            Self::Furnace => 20,
            Self::Cooling => 12,
            Self::Coiler => 18,
        }
    }

    /// 下一件能接什么。
    fn feeds(self) -> &'static [Self] {
        match self {
            Self::Furnace => &[Self::Press, Self::Stand],
            Self::Press | Self::Stand => &[Self::Press, Self::Stand, Self::Cooling],
            Self::Cooling => &[Self::Coiler],
            Self::Coiler => &[],
        }
    }

    /// `next` 紧接着自己时，两台主格隔几格。
    fn gap(self, next: Self) -> i32 {
        (self.length() + next.length()) / 2
    }
}

/// 一条排好的线。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    /// 加热炉的主格，线从这里数起。
    pub start: BlockPos,
    /// 几台机架，1 到 [`MAX_STANDS`]。
    pub stands: u8,
    /// 主机架是第几台机架，从 0 数。
    pub main: u8,
    /// 朝向，0 北、1 东、2 南、3 西。
    pub turn: u8,
}

/// 看一处排得怎样的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// 排成了线。
    Line(Line),
    /// 没排成。
    Broken,
    /// 旁边的区块没载入，说不准。
    Unloaded,
}

/// 各部件在当前方块表里的编号（朝北的那个）。
#[derive(Clone, Copy, Debug, Default)]
pub struct Parts([Option<BlockId>; 5]);

/// 往一边看下一件。
enum Next {
    Is(Part, BlockPos),
    None,
    Unloaded,
}

impl Parts {
    /// 按方块表解析；缺哪种，哪种就认不出。
    pub fn new(reg: &dyn BlockRegistry) -> Self {
        let part = |key: &str| reg.lookup(&format!("base:{key}"));
        let [stand, furnace, cooling, coiler] = PART_KEYS.map(part);
        Self([reg.lookup(PRESS), stand, furnace, cooling, coiler])
    }

    /// `block` 是哪种部件、朝哪边。
    pub fn of(&self, block: BlockId) -> Option<(Part, u8)> {
        self.0.iter().zip(Part::ALL).find_map(|(first, part)| {
            let turn = block.0.checked_sub((*first)?.0).filter(|t| *t < 4)?;
            Some((part, turn as u8))
        })
    }

    /// 朝向 `turn` 的 `part` 是哪个方块。
    pub fn block(&self, part: Part, turn: u8) -> Option<BlockId> {
        let at = Part::ALL.iter().position(|p| *p == part)?;
        Some(BlockId(self.0[at]?.0 + u32::from(turn)))
    }

    fn next(
        &self,
        world: &dyn BlockAccess,
        at: BlockPos,
        turn: u8,
        ways: impl Iterator<Item = (Part, i32)>,
    ) -> Next {
        let mut missing = false;
        for (part, by) in ways {
            let pos = at.offset(turned([by, 0, 0], turn));
            match world.block(pos) {
                None => missing = true,
                Some(b) if self.of(b) == Some((part, turn)) => return Next::Is(part, pos),
                Some(_) => {}
            }
        }
        if missing {
            Next::Unloaded
        } else {
            Next::None
        }
    }

    /// 从线上任意一台的主格 `at` 看整条线。
    pub fn line(&self, world: &dyn BlockAccess, at: BlockPos) -> Found {
        let Some(block) = world.block(at) else {
            return Found::Unloaded;
        };
        let Some((mut part, turn)) = self.of(block) else {
            return Found::Broken;
        };
        // 先走到加热炉那一端，再往卷取机那一端数。
        let mut start = at;
        for _ in 0..MAX_STANDS + 2 {
            if part == Part::Furnace {
                break;
            }
            let before = Part::ALL.into_iter().filter(|p| p.feeds().contains(&part));
            match self.next(world, start, turn, before.map(|p| (p, -p.gap(part)))) {
                Next::Is(p, pos) => (part, start) = (p, pos),
                Next::None => return Found::Broken,
                Next::Unloaded => return Found::Unloaded,
            }
        }
        if part != Part::Furnace {
            return Found::Broken;
        }
        let (mut pos, mut stands, mut main) = (start, 0, None);
        while part != Part::Coiler {
            let after = part.feeds().iter().map(|&p| (p, part.gap(p)));
            match self.next(world, pos, turn, after) {
                Next::Is(p, next) => (part, pos) = (p, next),
                Next::None => return Found::Broken,
                Next::Unloaded => return Found::Unloaded,
            }
            if part == Part::Press && main.replace(stands).is_some() {
                return Found::Broken;
            }
            stands += u8::from(matches!(part, Part::Press | Part::Stand));
            if usize::from(stands) > MAX_STANDS {
                return Found::Broken;
            }
        }
        main.map_or(Found::Broken, |main| {
            Found::Line(Line {
                start,
                stands,
                main,
                turn,
            })
        })
    }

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

impl Line {
    /// 线上每一台和它的主格，从加热炉数到卷取机。
    pub fn pieces(&self) -> impl Iterator<Item = (Part, BlockPos)> {
        let Self {
            start,
            stands,
            main,
            turn,
        } = *self;
        let middle = (0..stands).map(move |k| if k == main { Part::Press } else { Part::Stand });
        let rest = middle.chain([Part::Cooling, Part::Coiler]);
        let mut last = (Part::Furnace, 0);
        std::iter::once((Part::Furnace, start)).chain(rest.map(move |part| {
            last = (part, last.1 + last.0.gap(part));
            (part, start.offset(turned([last.1, 0, 0], turn)))
        }))
    }

    /// 主机架的主格。
    pub fn press(&self) -> BlockPos {
        let along = 13 + 6 * i32::from(self.main);
        self.start.offset(turned([along, 0, 0], self.turn))
    }

    /// 整条线朝北时的西、下、北角，相对加热炉的主格。
    pub fn corner(&self) -> [i32; 3] {
        [-Part::Furnace.length() / 2, 0, 0]
    }

    /// 从头到尾几格。
    pub fn length(&self) -> i32 {
        self.pieces().map(|(p, _)| p.length()).sum()
    }

    /// 一批最多压几份。
    pub fn runs(&self) -> u32 {
        LINE_RUNS[usize::from(self.stands).clamp(1, MAX_STANDS) - 1]
    }
}
