use mw_console::*;
use Role::*;

struct Team(Option<Standing>);
impl TeamDirectory for Team {
    fn standing(&self, account: u64, team: u32) -> Option<Standing> {
        if team != 1 {
            return None;
        }
        match account {
            10 => Some(Standing::Owner),
            11 => self.0,
            12 => Some(Standing::Guest),
            14 => Some(Standing::Member),
            _ => None,
        }
    }
    fn base_is_public(&self, team: u32, base: u32) -> bool {
        (team, base) == (1, 1)
    }
}
const TEAM: Team = Team(Some(Standing::Member));
const PUBLIC: Scope = Scope { team: 1, base: 1 };
const PRIVATE: Scope = Scope { team: 1, base: 2 };

#[test]
fn default_roles() {
    let t = RoleTable::new();
    for (account, scope, expected) in [
        (10, PUBLIC, Some(Manage)),
        (11, PUBLIC, Some(Operate)),
        (12, PUBLIC, Some(View)),
        (12, PRIVATE, None),
        (13, PUBLIC, None),
        (11, Scope { team: 2, base: 1 }, None),
    ] {
        assert_eq!(t.effective(&TEAM, account, scope), expected);
    }
}

#[test]
fn role_changes_and_denials() {
    let mut t = RoleTable::new();
    t.set(&TEAM, 10, 11, 1, View).unwrap();
    assert_eq!(t.effective(&TEAM, 11, PUBLIC), Some(View));
    let cmd = ConsoleCommand::PlaceOrder {
        recipe: "gear".into(),
        qty: 10,
        deadline_ms: None,
        desk: None,
        terminal: None,
    };
    assert_eq!(authorize(View, &cmd), Err(Denied { need: Operate }));
    let old = t.clone();
    assert_eq!(
        t.set(&TEAM, 10, 12, 1, Operate),
        Err(RoleError::ExceedsStanding)
    );
    assert_eq!(t.set(&TEAM, 11, 14, 1, View), Err(RoleError::NotManager));
    assert_eq!(t.set(&TEAM, 10, 10, 1, View), Err(RoleError::IsOwner));
    assert_eq!(t.set(&TEAM, 10, 13, 1, View), Err(RoleError::NotInTeam));
    assert_eq!(t, old);
}

#[test]
fn delegated_managers_only_lower() {
    let mut t = RoleTable::new();
    t.set(&TEAM, 10, 11, 1, Manage).unwrap();
    assert_eq!(t.effective(&TEAM, 11, PRIVATE), Some(Manage));
    t.set(&TEAM, 11, 14, 1, View).unwrap();
    assert_eq!(t.set(&TEAM, 11, 14, 1, Manage), Err(RoleError::OnlyLower));
    assert_eq!(t.set(&TEAM, 11, 14, 1, Operate), Err(RoleError::OnlyLower));
    assert_eq!(t.set(&TEAM, 11, 10, 1, View), Err(RoleError::IsOwner));
    t.set(&TEAM, 10, 14, 1, Operate).unwrap();
}

#[test]
fn standing_changes_apply_immediately() {
    let mut t = RoleTable::new();
    t.set(&TEAM, 10, 11, 1, Manage).unwrap();
    let guest = Team(Some(Standing::Guest));
    assert_eq!(t.effective(&guest, 11, PUBLIC), Some(View));
    assert_eq!(t.effective(&guest, 11, PRIVATE), None);
    assert_eq!(t.effective(&Team(None), 11, PUBLIC), None);
    for dir in [guest, Team(None)] {
        assert_eq!(t.set(&dir, 11, 14, 1, View), Err(RoleError::NotManager));
    }
    assert_eq!(t.effective(&TEAM, 11, PRIVATE), Some(Manage));
}

#[test]
fn role_table_codec_rejects_corruption() {
    let mut t = RoleTable::new();
    t.set(&TEAM, 10, 14, 1, Manage).unwrap();
    t.set(&TEAM, 10, 11, 1, View).unwrap();
    let mut reverse = RoleTable::new();
    reverse.set(&TEAM, 10, 11, 1, View).unwrap();
    reverse.set(&TEAM, 10, 14, 1, Manage).unwrap();
    let mut b = t.encode();
    assert_eq!(b, reverse.encode());
    assert_eq!(RoleTable::decode(&b), Ok(t));
    for i in 0..b.len() {
        assert_eq!(RoleTable::decode(&b[..i]), Err(DecodeError));
        b[i] ^= 0xff;
        assert_eq!(RoleTable::decode(&b), Err(DecodeError));
        b[i] ^= 0xff;
    }
}
