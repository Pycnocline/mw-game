//! 角色表只记录显式覆盖值。每次授权前重新检查当前队伍档位和基地可见性。
use crate::{codec, ConsoleCommand, DecodeError, Scope};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Role {
    View,
    Operate,
    Manage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Owner,
    Member,
    Guest,
}

pub trait TeamDirectory {
    fn standing(&self, account: u64, team: u32) -> Option<Standing>;
    fn base_is_public(&self, team: u32, base: u32) -> bool;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoleError {
    NotManager,
    IsOwner,
    NotInTeam,
    ExceedsStanding,
    OnlyLower,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RoleTable {
    roles: BTreeMap<(u64, u32), Role>,
}

impl RoleTable {
    pub fn new() -> Self {
        Self::default()
    }

    fn role(&self, standing: Standing, account: u64, team: u32) -> Role {
        match standing {
            Standing::Owner => Role::Manage,
            Standing::Member => self
                .roles
                .get(&(account, team))
                .copied()
                .unwrap_or(Role::Operate),
            Standing::Guest => Role::View,
        }
    }

    pub fn effective(&self, dir: &dyn TeamDirectory, account: u64, scope: Scope) -> Option<Role> {
        let s = dir.standing(account, scope.team)?;
        if s == Standing::Guest && !dir.base_is_public(scope.team, scope.base) {
            return None;
        }
        Some(self.role(s, account, scope.team))
    }

    pub fn set(
        &mut self,
        dir: &dyn TeamDirectory,
        by: u64,
        target: u64,
        team: u32,
        role: Role,
    ) -> Result<(), RoleError> {
        let actor = dir.standing(by, team).ok_or(RoleError::NotManager)?;
        if self.role(actor, by, team) != Role::Manage {
            return Err(RoleError::NotManager);
        }
        let standing = dir.standing(target, team).ok_or(RoleError::NotInTeam)?;
        if standing == Standing::Owner {
            return Err(RoleError::IsOwner);
        }
        if standing == Standing::Guest && role > Role::View {
            return Err(RoleError::ExceedsStanding);
        }
        if actor != Standing::Owner && role >= self.role(standing, target, team) {
            return Err(RoleError::OnlyLower);
        }
        self.roles.insert((target, team), role);
        Ok(())
    }

    pub fn encode(&self) -> Vec<u8> {
        codec::encode(1, &self.roles.iter().collect::<Vec<_>>())
    }
    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        Ok(Self {
            roles: codec::sorted(codec::decode(1, b)?)?,
        })
    }
}

pub fn required_role(cmd: &ConsoleCommand) -> Role {
    use ConsoleCommand::*;
    match cmd {
        SetAlertSubscription { .. } | PostMessage { .. } => Role::View,
        SetMachineEnabled { .. }
        | SetPriority { .. }
        | SetLabel { .. }
        | PlaceOrder { .. }
        | SetRecipe { .. }
        | CancelOrder { .. }
        | SetAlertRule { shared: false }
        | SetStewardRule
        | SaveBlueprint
        | PostRequest
        | ClaimRequest { .. }
        | CloseRequest { .. } => Role::Operate,
        SetTarget { .. } | SetAlertRule { shared: true } | SetBridgeChannel => Role::Manage,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Denied {
    pub need: Role,
}

pub fn authorize(role: Role, cmd: &ConsoleCommand) -> Result<(), Denied> {
    let need = required_role(cmd);
    if role < need {
        Err(Denied { need })
    } else {
        Ok(())
    }
}
