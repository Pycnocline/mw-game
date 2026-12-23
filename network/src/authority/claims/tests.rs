use super::*;
use crate::authority::grants::{AuthorityGrants, CommandPerm};
use crate::authority::srv_cmd::ServerCommand;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::TerrainModule;
use crate::web::ClaimStore;
use mw_runtime::{resolve_packs, MemoryStore, ModuleSet, WorldConfig, ENGINE_VERSION};
use mw_world::{Chunk, NameTable};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

fn plan(with: bool) -> PackPlan {
    let manifests = if with {
        vec![mw_mod_claims::MANIFEST]
    } else {
        Vec::new()
    };
    resolve_packs(ENGINE_VERSION, &manifests).unwrap()
}

fn server() -> ClaimsServer {
    open(&plan(true), &mut MemoryStore::default())
        .unwrap()
        .unwrap()
}

fn test_state(claims: Option<ClaimsServer>, grants: AuthorityGrants) -> AuthorityState {
    let names = NameTable::from_names(vec!["base:air".into(), "base:stone".into()]);
    let items = Arc::new(NameTable::from_names(vec![]));
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(
        names.clone(),
        BTreeMap::from([(ChunkPos::new(0, 0, 0), Chunk::default())]),
    ));
    let world = set.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        Arc::new(names),
        items,
        Arc::new(RwLock::new(BTreeMap::new())),
        BTreeMap::new(),
    );
    st.claims = claims;
    st.grants = grants;
    st
}

#[test]
fn only_a_plan_with_claims_gets_a_host_and_corrupt_state_refuses_to_open() {
    let mut store = MemoryStore::default();
    assert!(open(&plan(false), &mut store).unwrap().is_none());
    assert!(open(&plan(true), &mut store).unwrap().is_some());
    store.write_state(STATE_DOMAIN, b"corrupt").unwrap();
    assert!(open(&plan(true), &mut store).is_err());
}

#[test]
fn claim_and_team_commands_parse_and_default_permission_is_enabled() {
    assert_eq!(
        ServerCommand::parse("/claim").unwrap(),
        ServerCommand::Claim("claim".into())
    );
    assert_eq!(
        ServerCommand::parse("/claim -2 3").unwrap(),
        ServerCommand::Claim("claim -2 3".into())
    );
    assert_eq!(
        ServerCommand::parse("/unclaim 1 0").unwrap(),
        ServerCommand::Claim("unclaim 1 0".into())
    );
    assert_eq!(
        ServerCommand::parse("/team alpha").unwrap(),
        ServerCommand::Claim("team alpha".into())
    );
    assert_eq!(
        ServerCommand::parse("/team invite 2 member").unwrap(),
        ServerCommand::Claim("invite 2 member".into())
    );
    assert_eq!(
        ServerCommand::parse("/team public on").unwrap(),
        ServerCommand::Claim("public on".into())
    );
    assert_eq!(
        ServerCommand::parse("/claim").unwrap().required_perm(),
        CommandPerm::Claim
    );
    assert!(AuthorityGrants::new().has_command(PlayerId(5), CommandPerm::Claim));
    assert!(ServerCommand::parse("/claim 1").is_err());
    assert!(ServerCommand::parse("/team public maybe").is_err());
}

#[test]
fn access_file_and_claims_enforce_two_layer_write_permission() {
    let mut grants = AuthorityGrants::new();
    grants
        .grant(
            crate::authority::grants::hash_ticket(&[1; 32]),
            PlayerId(1),
            1,
            ChunkPos::new(0, 0, 0),
        )
        .unwrap();
    grants
        .grant(
            crate::authority::grants::hash_ticket(&[2; 32]),
            PlayerId(2),
            1,
            ChunkPos::new(0, 0, 0),
        )
        .unwrap();
    let mut st = test_state(Some(server()), grants);
    // Player 1 cannot claim a chunk outside their access-file grant.
    assert!(run(&mut st, PlayerId(1), "team alpha").is_ok());
    assert!(run(&mut st, PlayerId(1), "claim 9 9").is_err());
    // Player 1 claims allowed chunk (0, 0).
    assert!(run(&mut st, PlayerId(1), "claim 0 0").is_ok());
    assert!(st.claims_allow_edit(PlayerId(1), [1, 2, 3]));
    assert!(!st.claims_allow_edit(PlayerId(2), [1, 2, 3]));
    assert!(
        st.claims_allow_edit(PlayerId(2), [16, 2, 3]),
        "unclaimed chunk stays open to access file"
    );
    // Inviting player 2 as guest still blocks edits; member allows.
    run(&mut st, PlayerId(1), "invite 2 guest").unwrap();
    assert!(!st.claims_allow_edit(PlayerId(2), [1, 2, 3]));
    run(&mut st, PlayerId(1), "tier 2 member").unwrap();
    assert!(st.claims_allow_edit(PlayerId(2), [1, 2, 3]));
}

#[test]
fn web_claims_and_persistence_filter_private_and_survive_reopen() {
    let mut c = server();
    c.state.apply(1, 0, "team alpha").unwrap();
    c.state.apply(1, 0, "claim -1 2").unwrap();
    c.state.apply(1, 0, "invite 2 guest").unwrap();
    c.state.apply(3, 0, "team beta").unwrap();
    let store = ClaimStore::default();
    store.set(c.web_claims());
    let want = vec![ClaimArea {
        x: -16,
        z: 32,
        w: 16,
        h: 16,
        name: "alpha".into(),
    }];
    assert_eq!(store.of(1), want);
    assert_eq!(store.of(2), want);
    assert!(store.of(3).is_empty(), "other team hides private claim");

    c.state.apply(1, 0, "public on").unwrap();
    let mut saved = MemoryStore::default();
    c.save(&mut saved).unwrap();
    let reopened = open(&plan(true), &mut saved).unwrap().unwrap();
    store.set(reopened.web_claims());
    assert_eq!(store.of(3), want, "public claim visible after reopen");

    let mut reopened = reopened;
    reopened.state.apply(1, 0, "unclaim -1 2").unwrap();
    store.set(reopened.web_claims());
    assert!(store.of(1).is_empty());
    assert!(store.of(3).is_empty());
}
