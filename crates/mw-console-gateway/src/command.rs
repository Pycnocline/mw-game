//! Command channel: `POST /api/command`.
//!
//! The gateway checks everything that does not need the world (envelope,
//! device binding, rate, idempotency, view version, role) and hands the
//! accepted command to the host's [`CommandSink`]. The sink applies it through
//! the same validation as in-game input; the gateway never writes the world.
use mw_console::{authorize, Envelope, Ledger, LedgerCheck, Limiter, ParseError, Role, Scope};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::Mutex;

/// Why the host refused an otherwise valid command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// Short machine-readable reason, shown to the browser.
    pub reason: String,
}

/// The host side of the command channel.
pub trait CommandSink: Send + Sync {
    /// Role `account` currently holds in `scope`, or `None` if it may not see
    /// the base. Checked again for every command.
    fn role(&self, account: u64, scope: Scope) -> Option<Role>;
    /// Applies a command that passed the gateway's checks. Refusals are not
    /// recorded, so the browser may retry the same operation number.
    fn apply(&self, envelope: &Envelope) -> Result<Value, Refusal>;
}

const PER_MINUTE: u32 = 60;
const BURST: u32 = 20;
const OP_BITS: u32 = 40;

pub(crate) struct Commands {
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    ledger: Ledger,
    limits: BTreeMap<(u64, u32), Limiter>,
}

/// HTTP status line and JSON body.
pub(crate) type Outcome = (&'static str, String);

fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf29ce484222325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    })
}

fn no(status: &'static str, reason: &str) -> Outcome {
    (status, json!({"ok": false, "reason": reason}).to_string())
}

impl Commands {
    pub(crate) fn new() -> Self {
        Self {
            state: Mutex::new(State::default()),
        }
    }

    /// Runs one command for the paired `(account, device)`. `version` is the
    /// current view version, for `expect`.
    pub(crate) fn submit(
        &self,
        sink: &dyn CommandSink,
        who: (u64, u32),
        version: u64,
        body: &[u8],
        now_ms: u64,
    ) -> Outcome {
        let Ok(text) = std::str::from_utf8(body) else {
            return no("400 Bad Request", "invalid_json");
        };
        let env = match Envelope::from_json(text) {
            Ok(e) => e,
            Err(ParseError::UnknownCommand) => return no("400 Bad Request", "unknown_command"),
            Err(ParseError::MissingField(_)) => return no("400 Bad Request", "missing_field"),
            Err(_) => return no("400 Bad Request", "bad_argument"),
        };
        if (env.account, env.device) != who {
            return no("403 Forbidden", "wrong_device");
        }
        if env.op >> OP_BITS != 0 {
            return no("400 Bad Request", "bad_op");
        }
        // Operation numbers are per device; the ledger wants one number space
        // per account, so the device id goes in the high bits.
        let op = (u64::from(env.device) << OP_BITS) | env.op;
        let hash = fnv(&env.to_json());
        let Ok(mut st) = self.state.lock() else {
            return no("500 Internal Server Error", "unavailable");
        };
        match st.ledger.check(env.account, op, hash) {
            LedgerCheck::Replay(bytes) => {
                return ("200 OK", String::from_utf8_lossy(&bytes).into_owned())
            }
            LedgerCheck::Conflict => return no("409 Conflict", "op_reused"),
            LedgerCheck::Expired => return no("410 Gone", "op_expired"),
            LedgerCheck::New => {}
        }
        let limiter = st
            .limits
            .entry(who)
            .or_insert_with(|| Limiter::new(PER_MINUTE, BURST));
        if limiter.try_take(now_ms).is_err() {
            return no("429 Too Many Requests", "rate_limited");
        }
        if let Err(stale) = env.check_version(version) {
            return (
                "409 Conflict",
                json!({"ok": false, "reason": "stale", "current": stale.current}).to_string(),
            );
        }
        let Some(role) = sink.role(env.account, env.scope) else {
            return no("403 Forbidden", "no_access");
        };
        if authorize(role, &env.cmd).is_err() {
            return no("403 Forbidden", "role_too_low");
        }
        match sink.apply(&env) {
            Ok(result) => {
                let body = json!({"ok": true, "result": result}).to_string();
                st.ledger
                    .commit(env.account, op, hash, body.clone().into_bytes(), now_ms);
                ("200 OK", body)
            }
            Err(r) => no("422 Unprocessable Entity", &r.reason),
        }
    }
}

#[cfg(test)]
mod tests;
