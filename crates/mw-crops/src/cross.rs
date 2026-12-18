use crate::{inherit_traits, CropTable, Traits};
use mw_genome::{mutate_rows, purpose, Roller, SiteView};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mature {
    pub pos_id: u32,
    pub crop: u16,
    pub traits: Traits,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offspring {
    pub crop: u16,
    pub traits: Traits,
}

pub fn cross_chance(mature_neighbors: usize) -> u16 {
    match mature_neighbors {
        0 | 1 => 0,
        2 => 1000,
        3 => 1500,
        _ => 2000,
    }
}

// Keep row ordinals stable and separate from the crop choice and trait rolls.
struct Rows<'a>(&'a mut dyn Roller);
impl Roller for Rows<'_> {
    fn next(&mut self, p: u32) -> u16 {
        self.0.next(purpose::CROPS | 0x10000 | (p & 0xffff))
    }
}

pub fn try_cross(
    t: &CropTable,
    nb: &[Mature],
    site: &dyn SiteView,
    r: &mut dyn Roller,
) -> Option<Offspring> {
    let mut parents = nb.to_vec();
    parents.sort_by_key(|x| x.pos_id);
    parents.dedup_by_key(|x| x.pos_id);
    let n = parents.len();
    if n < 2 || r.next(purpose::CROPS | 1) >= cross_chance(n) {
        return None;
    }
    let i = usize::from(r.next(purpose::CROPS | 2)) % n;
    let j = usize::from(r.next(purpose::CROPS | 3)) % (n - 1);
    let (a, b) = (parents[i], parents[j + usize::from(j >= i)]);
    let hit = mutate_rows(&t.mutations, (a.crop, b.crop), site, &mut Rows(r)).hit;
    let crop = match hit {
        Some(row) => t.mutations.rules[row].result,
        None if r.next(purpose::CROPS | 4) < 5000 => a.crop,
        None => b.crop,
    };
    Some(Offspring {
        crop,
        traits: inherit_traits(a.traits, b.traits, r),
    })
}
