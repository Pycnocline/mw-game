//! 登录表单到远程连接配置：解析地址、认证，并记住服务器指纹与登录凭证。
//! 密码从不落盘；错误提示绝不包含密码或凭证。

mod saved;

use mw_net::{
    check_build, check_token, server_fingerprint, sign_in, AuthError, Kind, Mode, PackRequirements,
    RemoteConfig, Request, SignInError, Trust, ENGINE_VERSION,
};
use mw_ui::{i18n::tr, ConnectMode};
use std::net::{SocketAddr, ToSocketAddrs};

const DEFAULT_PORT: u16 = 28080;

/// 登录页要预填的上次服务器与账号。
pub(in crate::voxel_app) fn last_login() -> Option<(String, String)> {
    saved::load()
        .into_iter()
        .find(|e| e.token.is_some())
        .map(|e| (e.addr, e.name))
}

/// 记住过的服务器上次用的协议，最近用过的账号优先。
pub(in crate::voxel_app) fn server_modes() -> Vec<(String, ConnectMode)> {
    saved::load()
        .into_iter()
        .map(|e| (e.addr, e.mode))
        .collect()
}

/// 连不上时说清是哪种协议、哪个端口。
fn unreachable(mode: ConnectMode, port: u16) -> String {
    let key = match mode {
        ConnectMode::Auto => "desk.net.unreachable",
        ConnectMode::Quic => "desk.net.unreachable_quic",
        ConnectMode::Tcp => "desk.net.unreachable_tcp",
    };
    tr(key).replace("{port}", &port.to_string())
}

fn resolve(text: &str) -> Result<SocketAddr, String> {
    let found = text
        .parse::<SocketAddr>()
        .ok()
        .or_else(|| text.to_socket_addrs().ok()?.next())
        .or_else(|| (text, DEFAULT_PORT).to_socket_addrs().ok()?.next());
    found.ok_or_else(|| tr("desk.net.bad_addr"))
}

fn message(error: SignInError, mode: ConnectMode, port: u16) -> String {
    let key = match error {
        SignInError::Protocol => "desk.net.protocol",
        SignInError::Build(server) => {
            let text = tr("desk.net.build");
            return text
                .replace("{client}", client_build())
                .replace("{server}", &server);
        }
        SignInError::Unreachable(detail) => {
            eprintln!("sign in: {detail}");
            return unreachable(mode, port);
        }
        SignInError::ServerChanged => "desk.net.server_changed",
        SignInError::Expired => "desk.net.expired",
        SignInError::Rejected(reason) => match reason {
            AuthError::Credentials => "desk.net.credentials",
            AuthError::NameTaken => "desk.net.name_taken",
            AuthError::BadName => "desk.net.bad_name",
            AuthError::BadPassword => "desk.net.bad_password",
            AuthError::Invite => "desk.net.invite",
            AuthError::Locked => "desk.net.locked",
            AuthError::Full => "desk.net.full",
            AuthError::Storage => "desk.net.storage",
        },
    };
    tr(key)
}

fn client_build() -> &'static str {
    option_env!("MW_BUILD").unwrap_or_default()
}

/// 密码为空时用记住的凭证；否则登录或注册，并记住换到的凭证。
pub(in crate::voxel_app) fn enter(
    addr: &str,
    name: &str,
    password: &str,
    invite: &str,
    register: bool,
    choice: ConnectMode,
) -> Result<RemoteConfig, String> {
    let target = resolve(addr)?;
    let mode = match choice {
        ConnectMode::Auto => Mode::Auto,
        ConnectMode::Quic => Mode::Quic,
        ConnectMode::Tcp => Mode::Tcp,
    };
    let message = |error| message(error, choice, target.port());
    let entries = saved::load();
    // 指纹按地址记：同一服务器上的其他账号也沿用，第一次见到才现取。
    let pin = match entries.iter().find(|e| e.addr == addr) {
        Some(entry) => entry.pin.clone(),
        None => server_fingerprint(target, mode).map_err(message)?,
    };
    check_build(target, mode, &pin, client_build()).map_err(message)?;
    let token = if password.is_empty() && !register {
        let token = entries
            .iter()
            .find(|e| e.addr == addr && e.name == name)
            .and_then(|e| e.token)
            .ok_or_else(|| tr("desk.net.expired"))?;
        if let Err(error) = check_token(target, mode, &pin, token) {
            if error == SignInError::Expired {
                saved::remember(addr, name, &pin, None, choice);
            }
            return Err(message(error));
        }
        token
    } else {
        let kind = if register {
            Kind::Register
        } else {
            Kind::Login
        };
        let request = Request {
            kind,
            name,
            password,
            invite,
        };
        sign_in(target, mode, &pin, &request).map_err(message)?
    };
    saved::remember(addr, name, &pin, Some(token), choice);
    Ok(RemoteConfig {
        addr: target,
        trust: Trust::Pinned(pin),
        ticket: token,
        mode,
        expected_packs: PackRequirements::empty(ENGINE_VERSION),
        appearance_pack: None,
    })
}
