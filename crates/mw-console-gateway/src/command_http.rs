//! `POST /api/command` and `/api/command/confirm`.

use crate::gateway::Gateway;
use crate::http::{reply, Request};
use crate::server::{auth, fail, now_ms, Services};
use std::io;
use std::net::TcpStream;

/// For the confirm form the envelope and its ticket come out of the wrapper
/// body.
pub(crate) fn command(
    socket: &mut TcpStream,
    g: &Gateway,
    svc: &Services,
    req: &Request,
    confirm: Option<(u64, String)>,
) -> io::Result<()> {
    let Some(sink) = &svc.commands else {
        return reply(socket, "404 Not Found", "text/plain", "指令未启用");
    };
    let who = match auth(g, req) {
        Ok(who) => who,
        Err(e) => return fail(socket, e),
    };
    let (body, ticket) = match &confirm {
        Some((t, envelope)) => (envelope.as_bytes(), Some(*t)),
        None => (req.body.as_slice(), None),
    };
    let (status, out) =
        g.commands
            .submit(&**sink, who, svc.view.version(), (body, ticket), now_ms());
    reply(socket, status, "application/json", &out)
}
