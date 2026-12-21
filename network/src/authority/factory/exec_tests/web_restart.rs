//! 服务端重启后重发同一条网页指令：日志里的回执交还网关，不再执行第二次。

use super::*;
use crate::authority::factory::domain_tests::host_state_with;
use crate::authority::grants::CommandPerm;
use crate::authority::handoff::HandoffLog;
use crate::authority::handoff_replay::recover;
use crate::authority::web_step::attach;
use crate::web::{Action, Job, Shared, WebSetup};
use mw_console_gateway::{fingerprint, Envelope};
use mw_mod_factory::FactoryOp;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::mpsc::channel;

const PLAYER: PlayerId = PlayerId(9);

fn state() -> AuthorityState {
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    let host = FactoryHost::open(&registry(), items, &recipes, 1, None, 0).unwrap();
    let mut st = host_state_with(Some(host), &[("base:route_node", POS)]);
    st.sync_factory().unwrap();
    st.grants.grant_command(PLAYER, CommandPerm::Web);
    st.grants
        .grant([7; 32], PLAYER, 1, ChunkPos::new(0, 0, 0))
        .unwrap();
    st
}

/// 网页下单信封；账户 9 的第一台设备。
fn order(op: u64) -> String {
    let [x, y, z] = [POS.x, POS.y, POS.z];
    format!(
        r#"{{"account":9,"device":1,"op":{op},"scope":{{"team":9,"base":1}},"expect":null,"cmd":{{"type":"PlaceOrder","recipe":"copper_dust","qty":4,"deadline_ms":null,"desk":[{x},{y},{z}]}}}}"#
    )
}

fn run(st: &mut AuthorityState, envelope: &str, spec: &str) {
    let env = Envelope::from_json(envelope).unwrap();
    let (reply, _wait) = channel();
    let job = Job {
        player: PLAYER.0,
        action: Action::Op(FactoryOp {
            kind: Kind::Configure,
            pos: [POS.x, POS.y, POS.z],
            item: spec.into(),
            n: 1,
        }),
        reply,
        id: (env.device, env.op, fingerprint(&env)),
        claim: Default::default(),
    };
    st.run_web_job(&job).unwrap();
}

fn post(addr: SocketAddr, path: &str, token: &str, body: &str) -> String {
    let mut s = TcpStream::connect(addr).unwrap();
    let auth = if token.is_empty() {
        String::new()
    } else {
        format!("Authorization: Bearer {token}\r\n")
    };
    write!(
        s,
        "POST {path} HTTP/1.1\r\nHost: x\r\n{auth}Content-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out
}

#[test]
fn a_command_resent_after_a_restart_is_answered_from_the_journal() {
    let (journal, save) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut before = state();
    before.handoff = Some(HandoffLog::open(journal.path()).unwrap());
    run(&mut before, &order(1), "route:add:desk");
    run(&mut before, &order(2), "route:order:copper_dust:4");

    // 重启：新状态重放日志。网关目录是空的，模拟回执还没来得及写盘就崩溃。
    let mut after = state();
    after.handoff = before.handoff.take();
    recover(&mut after, 0).unwrap();
    let setup = WebSetup::new("127.0.0.1:0".parse().unwrap(), false, save.path()).unwrap();
    let shared = Shared::open(&setup).unwrap();
    let code = shared.issue_code(PLAYER.0).unwrap();
    let paired = post(
        shared.addr(),
        "/api/pair",
        "",
        &format!(r#"{{"code":"{code}"}}"#),
    );
    let token = paired
        .split(r#""token":""#)
        .nth(1)
        .unwrap_or_else(|| panic!("{paired}"));
    let token = token.split('"').next().unwrap().to_owned();
    // 回执交还之前不接指令。
    let early = post(shared.addr(), "/api/command", &token, &order(2));
    assert!(early.contains("starting"), "{early}");
    attach(&mut after, Some(shared.clone()));

    let again = post(shared.addr(), "/api/command", &token, &order(2));
    assert!(again.starts_with("HTTP/1.1 200"), "{again}");
    assert!(again.contains(r#""ok":true"#), "{again}");
    assert!(shared.ops().take().is_empty(), "nothing is queued again");
}
