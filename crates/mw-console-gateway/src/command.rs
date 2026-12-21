//! Command channel: `POST /api/command`.
//!
//! The gateway checks everything that does not need the world (envelope,
//! device binding, rate, idempotency, view version, role) and hands the
//! accepted command to the host's [`CommandSink`]. The sink applies it through
//! the same validation as in-game input; the gateway never writes the world.
use crate::receipts::Receipts;
use mw_console::{
    authorize, risk, Envelope, LedgerCheck, Limiter, ParseError, Risk, RiskCtx, Role, Scope,
    TicketError, Tickets, TICKET_MS,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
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
    /// What the host knows about the command's consequences, for deciding
    /// whether it needs a one-time confirmation. The default says nothing is
    /// risky.
    fn risk_ctx(&self, _envelope: &Envelope) -> RiskCtx {
        RiskCtx::default()
    }
    /// Applies a command that passed the gateway's checks. Refusals are not
    /// recorded, so the browser may retry the same operation number.
    fn apply(&self, envelope: &Envelope) -> Result<Value, Refusal>;
}

const PER_MINUTE: u32 = 60;
const BURST: u32 = 20;
/// Operation numbers stay below this so browsers can count in plain numbers.
const OP_BITS: u32 = 40;

pub(crate) struct Commands {
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    receipts: Receipts,
    tickets: BTreeMap<u64, Tickets>,
    limits: BTreeMap<(u64, u32), Limiter>,
    snapshots: BTreeMap<u64, u64>,
}

/// A snapshot copies the whole factory, so one per account per this long.
const SNAPSHOT_EVERY_MS: u64 = 5_000;

/// HTTP status line and JSON body.
pub(crate) type Outcome = (&'static str, String);

/// Digest of a command's content. A host that keeps its own journal stores it
/// with the operation and hands it back to
/// [`Gateway::restore_command`](crate::Gateway::restore_command).
pub fn fingerprint(envelope: &Envelope) -> u64 {
    let text = envelope.to_json();
    text.bytes().fold(0xcbf29ce484222325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    })
}

fn accepted(result: &Value) -> String {
    json!({"ok": true, "result": result}).to_string()
}

fn random_ticket() -> Option<u64> {
    let mut b = [0u8; 8];
    getrandom::fill(&mut b).ok()?;
    // Browsers read JSON numbers as doubles: keep the ticket exact (53 bits).
    Some(u64::from_le_bytes(b) >> 11)
}

fn no(status: &'static str, reason: &str) -> Outcome {
    (status, json!({"ok": false, "reason": reason}).to_string())
}

impl Commands {
    /// With `dir`, receipts survive restarts.
    pub(crate) fn open(dir: Option<PathBuf>) -> Result<Self, String> {
        Ok(Self {
            state: Mutex::new(State {
                receipts: Receipts::open(dir)?,
                ..State::default()
            }),
        })
    }

    /// Records an operation the host knows it has applied, as if it had just
    /// been answered. An existing receipt is kept.
    pub(crate) fn restore(
        &self,
        who: (u64, u32),
        op: u64,
        hash: u64,
        result: &Value,
        now_ms: u64,
    ) -> bool {
        self.state.lock().is_ok_and(|mut st| {
            let body = accepted(result).into_bytes();
            st.receipts.commit(who, op, hash, body, now_ms)
        })
    }

    /// Whether `account` may ask for another factory snapshot now.
    pub(crate) fn snapshot_allowed(&self, account: u64, now_ms: u64) -> bool {
        let Ok(mut st) = self.state.lock() else {
            return false;
        };
        let last = st.snapshots.get(&account);
        if last.is_some_and(|&t| now_ms.saturating_sub(t) < SNAPSHOT_EVERY_MS) {
            return false;
        }
        st.snapshots.insert(account, now_ms);
        true
    }

    /// Runs one command for the paired `(account, device)`. `version` is the
    /// current view version, for `expect`. A command the host calls risky is
    /// answered with a ticket; sending the same envelope again with that
    /// `ticket` runs it.
    pub(crate) fn submit(
        &self,
        sink: &dyn CommandSink,
        who: (u64, u32),
        version: u64,
        (body, ticket): (&[u8], Option<u64>),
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
        let hash = fingerprint(&env);
        let Ok(mut st) = self.state.lock() else {
            return no("500 Internal Server Error", "unavailable");
        };
        match st.receipts.check(who, env.op, hash) {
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
        if risk(&env.cmd, &sink.risk_ctx(&env)) == Risk::Confirm {
            let table = st.tickets.entry(env.account).or_default();
            table.prune(now_ms);
            let Some(id) = ticket else {
                let Some(id) = random_ticket() else {
                    return no("500 Internal Server Error", "unavailable");
                };
                table.issue(id, env.device, hash, now_ms);
                return (
                    "202 Accepted",
                    json!({"ok": false, "reason": "confirm_required", "ticket": id, "valid_ms": TICKET_MS})
                        .to_string(),
                );
            };
            if let Err(e) = table.redeem(id, env.device, hash, now_ms) {
                return match e {
                    TicketError::Expired => no("410 Gone", "ticket_expired"),
                    TicketError::Mismatch => no("409 Conflict", "ticket_mismatch"),
                    TicketError::Unknown => no("403 Forbidden", "ticket_unknown"),
                };
            }
        }
        match sink.apply(&env) {
            Ok(result) => {
                let body = accepted(&result);
                // The command has run, so a failed write is not an error here.
                let bytes = body.clone().into_bytes();
                if !st.receipts.commit(who, env.op, hash, bytes, now_ms) {
                    eprintln!("web console: could not save the command receipt");
                }
                ("200 OK", body)
            }
            Err(r) => no("422 Unprocessable Entity", &r.reason),
        }
    }
}

#[cfg(test)]
mod tests;
