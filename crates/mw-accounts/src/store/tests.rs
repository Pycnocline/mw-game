use super::*;

const T: Duration = Duration::ZERO;

fn policy() -> Policy {
    Policy {
        iterations: NonZeroU32::new(1000).unwrap(),
        ..Policy::default()
    }
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mw-accounts-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("accounts");
    let _ = std::fs::remove_file(&path);
    path
}

fn ask<'a>(kind: Kind, name: &'a str, password: &'a str) -> Request<'a> {
    Request {
        kind,
        name,
        password,
        invite: "",
    }
}

#[test]
fn register_login_and_reload_keep_the_same_player() {
    let path = scratch("reload");
    let store = FileAccounts::open(&path, policy()).unwrap();
    let first = store
        .authenticate(&ask(Kind::Register, "林间", "secret-1"), T)
        .unwrap();
    let second = store
        .authenticate(&ask(Kind::Register, "Rock", "secret-2"), T)
        .unwrap();
    assert_eq!(
        (first.player, second.player),
        (FIRST_PLAYER, FIRST_PLAYER + 1)
    );
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("secret-"));

    let store = FileAccounts::open(&path, policy()).unwrap();
    assert_eq!(
        store.resolve(&token_digest(&first.token)),
        Some(first.player)
    );
    let again = store
        .authenticate(&ask(Kind::Login, "rock", "secret-2"), T)
        .unwrap();
    assert_eq!((again.player, again.name.as_str()), (second.player, "Rock"));
    assert_ne!(again.token, second.token);
    assert_eq!(store.name_of(first.player).as_deref(), Some("林间"));
}

#[test]
fn rejects_wrong_password_taken_names_and_missing_invite() {
    let path = scratch("reject");
    let invite = Policy {
        invite: Some("open".into()),
        ..policy()
    };
    let store = FileAccounts::open(&path, invite).unwrap();
    let register = |name, password, invite| {
        store
            .authenticate(
                &Request {
                    kind: Kind::Register,
                    name,
                    password,
                    invite,
                },
                T,
            )
            .map(|s| s.player)
    };
    assert_eq!(register("ab", "secret", ""), Err(AuthError::Invite));
    assert_eq!(register("a b", "secret", "open"), Err(AuthError::BadName));
    assert_eq!(register("ab", "short", "open"), Err(AuthError::BadPassword));
    assert!(register("ab", "secret", "open").is_ok());
    assert_eq!(register("AB", "secret", "open"), Err(AuthError::NameTaken));
    for name in ["ab", "nobody"] {
        let wrong = store.authenticate(&ask(Kind::Login, name, "not-it"), T);
        assert_eq!(wrong.map(|s| s.player), Err(AuthError::Credentials));
    }
}

#[test]
fn reset_revokes_tokens_and_old_devices_are_dropped() {
    let path = scratch("revoke");
    let store = FileAccounts::open(&path, policy()).unwrap();
    let first = store
        .authenticate(&ask(Kind::Register, "ab", "secret"), T)
        .unwrap();
    for _ in 0..TOKENS_PER_ACCOUNT {
        store
            .authenticate(&ask(Kind::Login, "ab", "secret"), T)
            .unwrap();
    }
    assert_eq!(store.resolve(&token_digest(&first.token)), None);
    let last = store
        .authenticate(&ask(Kind::Login, "ab", "secret"), T)
        .unwrap();
    store.reset_password("AB", "changed").unwrap();
    assert_eq!(store.resolve(&token_digest(&last.token)), None);
    assert!(store
        .authenticate(&ask(Kind::Login, "ab", "changed"), T)
        .is_ok());
}

#[test]
fn a_damaged_file_is_not_overwritten() {
    let path = scratch("damaged");
    std::fs::write(&path, "not an account\n").unwrap();
    assert!(FileAccounts::open(&path, policy()).is_err());
}
