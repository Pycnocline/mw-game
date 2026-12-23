use crate::{Flags, PlayerId, Registry, Team, TeamError, TeamError::*, TeamId, Tier};
impl Registry {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn team_of(&self, p: PlayerId) -> Option<TeamId> {
        self.players.get(&p).map(|v| v.0)
    }
    fn managed(&self, by: PlayerId) -> Result<TeamId, TeamError> {
        let t = self.team_of(by).ok_or(NotOwner)?;
        if self.teams[&t].owner != by {
            return Err(NotOwner);
        }
        Ok(t)
    }
    pub fn create_team(&mut self, owner: PlayerId, name: &str) -> Result<TeamId, TeamError> {
        if self.players.contains_key(&owner) {
            return Err(AlreadyInTeam);
        }
        let t = self.last.checked_add(1).ok_or(Exhausted)?;
        self.last = t;
        self.players.insert(owner, (t, Tier::Member));
        self.teams.insert(
            t,
            Team {
                owner,
                name: name.into(),
                flags: Flags::default(),
                members: 1,
                used: 0,
            },
        );
        Ok(t)
    }
    pub fn invite(&mut self, by: PlayerId, who: PlayerId, tier: Tier) -> Result<(), TeamError> {
        let id = self.managed(by)?;
        if tier == Tier::Other {
            return Err(InvalidTier);
        }
        if self.players.contains_key(&who) {
            return Err(AlreadyInTeam);
        }
        if tier == Tier::Member {
            let team = self.teams.get_mut(&id).ok_or(NoSuchTeam)?;
            team.members = team.members.checked_add(1).ok_or(Exhausted)?;
        }
        self.players.insert(who, (id, tier));
        Ok(())
    }
    pub fn join(&mut self, who: PlayerId, id: TeamId) -> Result<(), TeamError> {
        let team = self.teams.get(&id).ok_or(NoSuchTeam)?;
        if !team.flags.free_join {
            return Err(Closed);
        }
        self.invite(team.owner, who, Tier::Member)
    }
    pub fn set_tier(&mut self, by: PlayerId, who: PlayerId, tier: Tier) -> Result<(), TeamError> {
        let id = self.managed(by)?;
        if by == who {
            return Err(IsOwner);
        }
        if tier == Tier::Other {
            return Err(InvalidTier);
        }
        let (t, old) = self.players.get_mut(&who).ok_or(NotMember)?;
        if id != *t {
            return Err(NotMember);
        }
        if *old != tier {
            let team = self.teams.get_mut(t).ok_or(NoSuchTeam)?;
            team.members = if tier == Tier::Member {
                team.members.checked_add(1).ok_or(Exhausted)?
            } else {
                team.members - 1
            };
            *old = tier;
        }
        Ok(())
    }
    pub fn remove(&mut self, by: PlayerId, who: PlayerId) -> Result<(), TeamError> {
        let (t, tier) = *self.players.get(&who).ok_or(NotMember)?;
        let team = self.teams.get_mut(&t).ok_or(NoSuchTeam)?;
        if by != who && by != team.owner {
            return Err(NotOwner);
        }
        if who == team.owner {
            return Err(IsOwner);
        }
        if tier == Tier::Member {
            team.members -= 1
        }
        self.players.remove(&who);
        Ok(())
    }
    pub fn disband(&mut self, by: PlayerId) -> Result<(), TeamError> {
        let id = self.managed(by)?;
        self.claims.retain(|_, t| *t != id);
        self.players.retain(|_, (t, _)| *t != id);
        self.teams.remove(&id);
        Ok(())
    }
    pub fn set_flags(&mut self, by: PlayerId, f: Flags) -> Result<(), TeamError> {
        let id = self.managed(by)?;
        self.teams.get_mut(&id).ok_or(NoSuchTeam)?.flags = f;
        Ok(())
    }
    pub fn flags(&self, t: TeamId) -> Option<Flags> {
        self.teams.get(&t).map(|team| team.flags)
    }
    /// Returns the team's display name if it exists.
    pub fn team_name(&self, t: TeamId) -> Option<&str> {
        self.teams.get(&t).map(|team| team.name.as_str())
    }
    /// Returns every `(player_id, team_id)` membership pair in ascending player order.
    pub fn memberships(&self) -> Vec<(PlayerId, TeamId)> {
        self.players.iter().map(|(&p, &(t, _))| (p, t)).collect()
    }
}
