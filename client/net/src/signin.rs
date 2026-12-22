//! 进服前的账号认证：固定服务器身份，用账号密码换登录凭证，或核对记住的凭证。
//! 只做网络往返，记什么、记在哪由调用方决定。

use crate::{Mode, Trust};
use mw_network::authority::{accounts_api, LiveClient};
use mw_network::RequestError;
use std::future::Future;
use std::net::SocketAddr;

pub use accounts_api::{AuthError, Kind, Request};

/// 认证失败的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignInError {
    /// 连不上，或服务端没开账号登录。
    Unreachable(String),
    /// 服务器公钥和记住的不一样。
    ServerChanged,
    /// 记住的登录凭证被服务端拒绝。
    Expired,
    /// 账号或密码等被拒。
    Rejected(AuthError),
}

fn classify(error: impl std::fmt::Display) -> SignInError {
    let text = format!("{error:#}");
    if text.contains("public key changed") {
        SignInError::ServerChanged
    } else {
        SignInError::Unreachable(text)
    }
}

fn block_on<T>(future: impl Future<Output = T>) -> Result<T, SignInError> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| SignInError::Unreachable(e.to_string()))?;
    Ok(runtime.block_on(future))
}

/// 第一次连接这个地址时取服务器公钥指纹；之后调用方一直按记住的指纹连。
pub fn server_fingerprint(addr: SocketAddr) -> Result<String, SignInError> {
    block_on(mw_network::observe_fingerprint(addr, Mode::Auto))?.map_err(classify)
}

/// 注册或登录，返回 32 字节登录凭证。
pub fn sign_in(
    addr: SocketAddr,
    pin: &str,
    request: &Request<'_>,
) -> Result<[u8; 32], SignInError> {
    // 认证请求本身不带凭证，这里的全零票据不会被发送。
    let client = LiveClient::new(addr, Trust::Pinned(pin.to_owned()), [0; 32]);
    let reply = block_on(client.authenticate(Mode::Auto, request))?;
    reply
        .map_err(classify)?
        .map(|session| session.token)
        .map_err(SignInError::Rejected)
}

/// 记住的凭证是否还能进服。
pub fn check_token(addr: SocketAddr, pin: &str, token: [u8; 32]) -> Result<(), SignInError> {
    let client = LiveClient::new(addr, Trust::Pinned(pin.to_owned()), token);
    let reply = block_on(client.fetch_requirements(Mode::Auto, None))?;
    reply.map(|_| ()).map_err(|error| {
        if RequestError::of(&error) == Some(RequestError::Rejected) {
            SignInError::Expired
        } else {
            classify(error)
        }
    })
}
