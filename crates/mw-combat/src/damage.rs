use crate::Shield;

/// Return damage still taken after armor, in whole points.
pub trait Armor {
    fn reduce(&self, dmg: u32) -> u32;
}
pub struct NoArmor;
impl Armor for NoArmor {
    fn reduce(&self, dmg: u32) -> u32 {
        dmg
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resolved {
    pub blocked: u32,
    pub armor_reduced: u32,
    pub taken: u32,
}
pub fn resolve(
    shield: Option<&mut Shield>,
    armor: &dyn Armor,
    dmg: u32,
    facing: (i32, i32),
    from: (i32, i32),
    now_ms: u64,
) -> Resolved {
    let blocked = shield.map_or(0, |s| s.block(dmg, facing, from, now_ms).blocked);
    let passed = dmg - blocked;
    let taken = armor.reduce(passed).min(passed);
    Resolved {
        blocked,
        armor_reduced: passed - taken,
        taken,
    }
}
