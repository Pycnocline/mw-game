//! 一座环属于哪座熔星炉、那座炉子现在怎么样。附加在环的数据后面，存盘和联机都用它。
use mw_structure::Facing;
use mw_world::BlockPos;

/// 炉子最后一次看到时的样子。离得远、区块没载入时就按它画。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Upkeep {
    /// 成形。
    Whole,
    /// 控制器还在，缺了几块。
    Broken,
    /// 控制器拆掉了，只剩环。
    Gone,
}

/// 一座环所属的熔星炉。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owner {
    /// 控制器位置。
    pub controller: BlockPos,
    /// 炉子怎么样。
    pub upkeep: Upkeep,
    /// 这次打开以后见过它成形。
    proven: bool,
}

impl Owner {
    /// 刚成形的炉子。
    #[must_use]
    pub fn new(controller: BlockPos) -> Self {
        Self {
            controller,
            upkeep: Upkeep::Whole,
            proven: true,
        }
    }

    /// 按现在认得的熔星炉（控制器、朝向、成没成形）更新，返回变了没有。`known` 回答那一格的
    /// 区块载入了没有；没载入又不认得时保持原样。
    pub fn check(
        &mut self,
        tracked: &[(BlockPos, Facing, bool)],
        known: impl Fn(BlockPos) -> bool,
    ) -> bool {
        let old = self.upkeep;
        let mut found = tracked.iter().filter(|(p, ..)| *p == self.controller);
        match found.next() {
            Some((.., true)) => (self.upkeep, self.proven) = (Upkeep::Whole, true),
            // 刚读档时区块一块块地来，没来齐也不成形，见过它成形以后才算真的缺了。
            Some(_) if self.proven && old == Upkeep::Whole => self.upkeep = Upkeep::Broken,
            None if known(self.controller) => self.upkeep = Upkeep::Gone,
            _ => {}
        }
        self.upkeep != old
    }
}

const STATES: [(Upkeep, &str); 3] = [
    (Upkeep::Whole, "whole"),
    (Upkeep::Broken, "broken"),
    (Upkeep::Gone, "gone"),
];

/// 大环属于哪座熔星炉，附加在大环的数据后面。
#[must_use]
pub fn encode_owner(owner: Owner) -> Vec<u8> {
    let at = owner.controller;
    let states = STATES.iter().find(|(s, _)| *s == owner.upkeep);
    let state = states.map_or("whole", |(_, name)| name);
    format!("forge {} {} {} {state}\n", at.x, at.y, at.z).into_bytes()
}

/// 解出大环属于哪座熔星炉；独立的大环没有。
#[must_use]
pub fn decode_owner(note: &[u8]) -> Option<Owner> {
    let text = std::str::from_utf8(note).ok()?;
    let line = text.lines().find_map(|l| l.strip_prefix("forge "))?;
    let mut parts = line.split(' ');
    let mut next = || parts.next()?.parse().ok();
    let controller = BlockPos::new(next()?, next()?, next()?);
    let state = parts.next()?;
    let (upkeep, _) = STATES.into_iter().find(|(_, name)| *name == state)?;
    Some(Owner {
        controller,
        upkeep,
        proven: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: BlockPos = BlockPos::new(-7, 80, 12);

    #[test]
    fn owners_round_trip() {
        for (upkeep, _) in STATES {
            let owner = Owner {
                controller: AT,
                upkeep,
                proven: false,
            };
            assert_eq!(decode_owner(&encode_owner(owner)), Some(owner));
        }
        assert_eq!(decode_owner(b"seat 1 2 3\n"), None);
        assert_eq!(decode_owner(b"forge 1 2 3 odd\n"), None);
    }

    #[test]
    fn a_forge_is_remembered_as_last_seen() {
        let seen = |formed| [(AT, Facing::North, formed)];
        let mut owner = decode_owner(&encode_owner(Owner::new(AT))).unwrap();
        // 刚读档，区块还没来齐。
        assert!(!owner.check(&seen(false), |_| true));
        assert!(!owner.check(&[], |_| false));
        assert!(!owner.check(&seen(true), |_| true));
        assert!(owner.check(&seen(false), |_| true));
        assert_eq!(owner.upkeep, Upkeep::Broken);
        assert!(!owner.check(&[], |_| false), "走远了照旧");
        assert!(owner.check(&[], |_| true));
        assert_eq!(owner.upkeep, Upkeep::Gone);
        // 只放回控制器还不算有炉子。
        assert!(!owner.check(&seen(false), |_| true));
        assert!(owner.check(&seen(true), |_| true));
    }
}
