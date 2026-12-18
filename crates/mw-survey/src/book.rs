use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waypoint {
    pub id: u32,
    pub name: String,
    pub color: [u8; 3],
    pub pos: [i64; 3],
    pub team: bool,
    pub beam: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BookError {
    BadName,
    Full,
    NoSuchId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Book {
    pub(crate) next: u64,
    pub(crate) points: BTreeMap<u32, Waypoint>,
    pub(crate) deaths: Vec<[i64; 3]>,
}

impl Default for Book {
    fn default() -> Self {
        Self {
            next: 1,
            points: BTreeMap::new(),
            deaths: vec![],
        }
    }
}

pub(crate) fn valid_name(s: &str) -> bool {
    (1..=24).contains(&s.trim().chars().count()) && !s.chars().any(char::is_control)
}

impl Book {
    pub(crate) const LIMIT: usize = 256;
    pub fn add(&mut self, name: &str, color: [u8; 3], pos: [i64; 3]) -> Result<u32, BookError> {
        if !valid_name(name) {
            return Err(BookError::BadName);
        }
        if self.points.len() >= Self::LIMIT {
            return Err(BookError::Full);
        }
        let id = u32::try_from(self.next).map_err(|_| BookError::Full)?;
        self.points.insert(
            id,
            Waypoint {
                id,
                name: name.trim().to_owned(),
                color,
                pos,
                team: false,
                beam: true,
            },
        );
        self.next += 1;
        Ok(id)
    }
    pub fn get(&self, id: u32) -> Option<&Waypoint> {
        self.points.get(&id)
    }
    pub fn waypoints(&self) -> impl Iterator<Item = &Waypoint> {
        self.points.values()
    }
    pub fn remove(&mut self, id: u32) -> Result<(), BookError> {
        self.points
            .remove(&id)
            .map(|_| ())
            .ok_or(BookError::NoSuchId)
    }
    pub fn set_team(&mut self, id: u32, on: bool) -> Result<(), BookError> {
        self.points.get_mut(&id).ok_or(BookError::NoSuchId)?.team = on;
        Ok(())
    }
    pub fn set_beam(&mut self, id: u32, on: bool) -> Result<(), BookError> {
        self.points.get_mut(&id).ok_or(BookError::NoSuchId)?.beam = on;
        Ok(())
    }
    pub fn record_death(&mut self, pos: [i64; 3]) {
        self.deaths.insert(0, pos);
        self.deaths.truncate(3);
    }
    pub fn deaths(&self) -> &[[i64; 3]] {
        &self.deaths
    }
    pub fn team_visible(&self) -> Vec<&Waypoint> {
        self.waypoints().filter(|p| p.team).collect()
    }
}
