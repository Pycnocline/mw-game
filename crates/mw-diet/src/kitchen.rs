use std::collections::{BTreeSet, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    pub members: Vec<(Pos, u32)>,
    pub excluded: u32,
}
pub fn layout(hub: Pos, parts: &[Pos]) -> Layout {
    let mut pending: BTreeSet<_> = parts.iter().copied().collect();
    pending.remove(&hub);
    let mut fringe = VecDeque::from([(hub, 0u32)]);
    let mut members = Vec::new();
    while let Some((p, dist)) = fringe.pop_front() {
        for (x, y, z) in [
            (-1, 0, 0),
            (1, 0, 0),
            (0, -1, 0),
            (0, 1, 0),
            (0, 0, -1),
            (0, 0, 1),
        ] {
            let (Some(x), Some(y), Some(z)) =
                (p.x.checked_add(x), p.y.checked_add(y), p.z.checked_add(z))
            else {
                continue;
            };
            let q = Pos { x, y, z };
            if pending.remove(&q) {
                let entry = (q, dist + 1);
                members.push(entry);
                fringe.push_back(entry);
            }
        }
    }
    members.sort_by_key(|&(p, d)| (d, p));
    let excluded = members.len().saturating_sub(32) as u32;
    members.truncate(32);
    Layout { members, excluded }
}

#[derive(Clone, Debug)]
pub struct LayoutCache {
    hub: Pos,
    parts: BTreeSet<Pos>,
    cached: Layout,
}
impl LayoutCache {
    pub fn new(hub: Pos, parts: &[Pos]) -> Self {
        Self {
            hub,
            parts: parts.iter().copied().collect(),
            cached: layout(hub, parts),
        }
    }
    pub fn set(&mut self, part: Pos, present: bool) {
        let changed = if present {
            self.parts.insert(part)
        } else {
            self.parts.remove(&part)
        };
        if changed {
            self.cached = layout(self.hub, &self.parts.iter().copied().collect::<Vec<_>>());
        }
    }
    pub fn get(&self) -> &Layout {
        &self.cached
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cabinet {
    pub pos: Pos,
    pub dist: u32,
    pub reserved: bool,
    pub slots: Vec<Option<(String, u32)>>,
}
impl Cabinet {
    pub fn new(pos: Pos, dist: u32) -> Self {
        Self {
            pos,
            dist,
            reserved: false,
            slots: vec![None; 18],
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Kitchen {
    pub cabinets: Vec<Cabinet>,
    pub water_micro: u32,
    pub processes: BTreeSet<String>,
}
