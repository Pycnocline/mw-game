use crate::{Col, PlayerId, Registry, Team, TeamId, Tier};
use serde::Deserialize;

#[derive(Deserialize)]
struct Records(
    u8,
    TeamId,
    Vec<(TeamId, Team)>,
    Vec<(PlayerId, (TeamId, Tier))>,
    Vec<(Col, TeamId)>,
);
impl Registry {
    pub fn to_bytes(&self) -> Vec<u8> {
        // Sorted pairs also preserve composite keys. Derived counters are omitted.
        serde_json::to_vec(&(
            1u8,
            self.last,
            self.teams.iter().collect::<Vec<_>>(),
            self.players.iter().collect::<Vec<_>>(),
            self.claims.iter().collect::<Vec<_>>(),
        ))
        .expect("finite registry")
    }
    pub fn from_bytes(b: &[u8]) -> Result<Self, String> {
        let Records(v, last, teams, people, cols) =
            serde_json::from_slice(b).map_err(|e| e.to_string())?;
        if v != 1 {
            return Err("unknown registry version".into());
        }
        let mut r = Self {
            last,
            ..Self::new()
        };
        for (id, t) in teams {
            if id == 0 || id > last || r.teams.insert(id, t).is_some() {
                return Err("invalid team id".into());
            }
        }
        for (p, (id, tier)) in people {
            let t = r.teams.get_mut(&id).ok_or("unknown team")?;
            if tier == Tier::Other || r.players.insert(p, (id, tier)).is_some() {
                return Err("invalid membership".into());
            }
            if tier == Tier::Member {
                t.members = t.members.checked_add(1).ok_or("too many members")?
            }
        }
        for (&id, t) in &r.teams {
            if r.players.get(&t.owner) != Some(&(id, Tier::Member)) {
                return Err("missing team owner".into());
            }
        }
        for (col, id) in cols {
            let t = r.teams.get_mut(&id).ok_or("orphan column")?;
            if r.claims.insert(col, id).is_some() {
                return Err("duplicate column".into());
            }
            t.used = t.used.checked_add(1).ok_or("too many columns")?;
        }
        Ok(r)
    }
}
