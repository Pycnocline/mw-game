//! `/forceload` 解析、权限标记与补全测试。

use mw_chat::spec::suggest_for;
use mw_chat::{parse, Command, ForceloadOp, ForceloadRemove};

#[test]
fn parses_all_forceload_subcommands() {
    assert_eq!(
        parse("/forceload add").unwrap(),
        Command::Forceload(ForceloadOp::Add {
            center: None,
            radius_h: 0,
            radius_v: 1
        })
    );
    assert_eq!(
        parse("/forceload add 2 0").unwrap(),
        Command::Forceload(ForceloadOp::Add {
            center: None,
            radius_h: 2,
            radius_v: 0
        })
    );
    assert_eq!(
        parse("/forceload add 3 -1 4 1 2").unwrap(),
        Command::Forceload(ForceloadOp::Add {
            center: Some([3, -1, 4]),
            radius_h: 1,
            radius_v: 2
        })
    );
    assert_eq!(
        parse("/forceload remove").unwrap(),
        Command::Forceload(ForceloadOp::Remove(ForceloadRemove::Here))
    );
    assert_eq!(
        parse("/forceload remove all").unwrap(),
        Command::Forceload(ForceloadOp::Remove(ForceloadRemove::All))
    );
    assert_eq!(
        parse("/forceload remove 42").unwrap(),
        Command::Forceload(ForceloadOp::Remove(ForceloadRemove::Id(42)))
    );
    assert_eq!(
        parse("/forceload remove 1 2 3").unwrap(),
        Command::Forceload(ForceloadOp::Remove(ForceloadRemove::At([1, 2, 3])))
    );
    assert_eq!(
        parse("/forceload list").unwrap(),
        Command::Forceload(ForceloadOp::List)
    );
    assert_eq!(
        parse("/forceload query 1 2 3").unwrap(),
        Command::Forceload(ForceloadOp::Query {
            center: Some([1, 2, 3])
        })
    );
    assert!(parse("/forceload add 0 0 0 99").is_err());
    assert!(parse("/forceload unknown").is_err());
}

#[test]
fn forceload_is_privileged_and_suggests_subcommands() {
    let cmd = parse("/forceload list").unwrap();
    assert_eq!(cmd.name(), "forceload");
    assert!(cmd.is_privileged());
    assert!(suggest_for("/force", false).is_empty());
    assert_eq!(suggest_for("/force", true), vec!["/forceload"]);
    assert_eq!(
        suggest_for("/forceload ", true),
        vec![
            "/forceload add",
            "/forceload list",
            "/forceload query",
            "/forceload remove"
        ]
    );
}
