use mw_console::*;
use ConsoleCommand::*;
use Role::*;

fn envelope(cmd: ConsoleCommand) -> Envelope {
    Envelope {
        account: u64::MAX,
        device: 11,
        op: 42,
        scope: Scope { team: 1, base: 2 },
        expect: Some(40),
        cmd,
    }
}

#[test]
fn exhaustive_command_roles_and_roundtrips() {
    let cases = [
        (
            SetMachineEnabled {
                machine: 3,
                enabled: true,
            },
            Operate,
        ),
        (
            SetPriority {
                target: 8,
                level: 3,
            },
            Operate,
        ),
        (
            SetLabel {
                target: 8,
                label: "装配".into(),
            },
            Operate,
        ),
        (
            PlaceOrder {
                recipe: "gear".into(),
                qty: 10,
                deadline_ms: None,
                desk: None,
                terminal: None,
            },
            Operate,
        ),
        (
            CancelOrder {
                order: 9,
                terminal: None,
            },
            Operate,
        ),
        (
            SetTarget {
                item: "gear".into(),
                keep_at_least: 15,
                keep_at_most: Some(20),
                node: None,
                terminal: None,
            },
            Manage,
        ),
        (SetAlertSubscription { rule: 1, on: true }, View),
        (SetAlertRule { shared: false }, Operate),
        (SetAlertRule { shared: true }, Manage),
        (SetStewardRule, Operate),
        (SetBridgeChannel, Manage),
        (SaveBlueprint, Operate),
        (
            PostMessage {
                text: "开工".into(),
            },
            View,
        ),
        (PostRequest, Operate),
        (ClaimRequest { id: 8 }, Operate),
        (CloseRequest { id: 8 }, Operate),
    ];
    for (cmd, need) in cases {
        assert_eq!(required_role(&cmd), need);
        for role in [View, Operate, Manage] {
            assert_eq!(
                authorize(role, &cmd),
                if role >= need {
                    Ok(())
                } else {
                    Err(Denied { need })
                }
            );
        }
        let env = envelope(cmd);
        assert_eq!(Envelope::from_json(&env.to_json()), Ok(env));
    }
}

#[test]
fn json_contract_and_stale_views() {
    use ParseError::*;
    let env = envelope(SetLabel {
        target: 11,
        label: "a".repeat(32),
    });
    let s = env.to_json();
    assert_eq!(Envelope::from_json(&s), Ok(env.clone()));
    assert_eq!(env.check_version(41), Err(Stale { current: 41 }));
    assert_eq!(env.check_version(40), Ok(()));
    assert_eq!(
        Envelope::from_json(&s.replace("SetLabel", "GiveItem")),
        Err(UnknownCommand)
    );
    assert_eq!(
        Envelope::from_json(r#"{"type":"GiveItem"}"#),
        Err(UnknownCommand)
    );
    assert_eq!(
        Envelope::from_json(&s.replace(&"a".repeat(32), &"测".repeat(11))),
        Err(BadArgument)
    );
    assert_eq!(
        Envelope::from_json(&s.replace("\"op\":42,", "")),
        Err(MissingField("op"))
    );
    assert_eq!(
        Envelope::from_json(&s.replace("\"op\":42,", "\"op\":42,\"op\":43,")),
        Err(BadArgument)
    );
    assert_eq!(
        Envelope::from_json(&s.replace("\"target\":11,", "\"target\":11,\"target\":12,")),
        Err(BadArgument)
    );
    assert_eq!(
        Envelope::from_json(&s.replace("\"target\":11,", "\"target\":11,\"extra\":12,")),
        Err(BadArgument)
    );
    assert_eq!(Envelope::from_json("{"), Err(InvalidJson));
    let unit = envelope(SaveBlueprint)
        .to_json()
        .replace("\"type\":", "\"extra\":1,\"type\":");
    assert_eq!(Envelope::from_json(&unit), Err(BadArgument));
    let order = r#"{"account":1,"device":1,"op":7,"scope":{"team":1,"base":2},"cmd":{"type":"PlaceOrder","recipe":"a","qty":2}}"#;
    let parsed = Envelope::from_json(order).unwrap();
    assert_eq!(parsed.check_version(23), Ok(()));
    assert!(matches!(
        parsed.cmd,
        PlaceOrder {
            deadline_ms: None,
            ..
        }
    ));
}

#[test]
fn confirmation_thresholds() {
    let mut ctx = RiskCtx::default();
    let cancel = CancelOrder {
        order: 1,
        terminal: None,
    };
    assert_eq!(risk(&cancel, &ctx), Risk::Normal);
    ctx.order_in_progress = true;
    assert_eq!(risk(&cancel, &ctx), Risk::Confirm);
    let off = SetMachineEnabled {
        machine: 1,
        enabled: false,
    };
    ctx.machines_affected = 19;
    assert_eq!(risk(&off, &ctx), Risk::Normal);
    ctx.machines_affected = 20;
    assert_eq!(risk(&off, &ctx), Risk::Confirm);
    assert_eq!(
        risk(
            &SetMachineEnabled {
                machine: 1,
                enabled: true
            },
            &ctx
        ),
        Risk::Normal
    );
    let target = SetTarget {
        item: "gear".into(),
        keep_at_least: 5,
        keep_at_most: None,
        node: None,
        terminal: None,
    };
    assert_eq!(risk(&target, &ctx), Risk::Normal);
    ctx.target_triggers_orders = true;
    assert_eq!(risk(&target, &ctx), Risk::Confirm);
    assert_eq!(risk(&SetStewardRule, &ctx), Risk::Normal);
}

#[test]
fn set_recipe_parses_and_needs_the_operate_role() {
    let text = r#"{"account":1,"device":1,"op":3,"scope":{"team":1,"base":1},"cmd":{"type":"SetRecipe","at":[1,2,3],"recipe":null}}"#;
    let parsed = Envelope::from_json(text).unwrap();
    assert_eq!(
        parsed.cmd,
        SetRecipe {
            at: [1, 2, 3],
            recipe: None
        }
    );
    assert_eq!(required_role(&parsed.cmd), Operate);
    assert!(Envelope::from_json(&text.replace("\"at\":[1,2,3],", "")).is_err());
}
