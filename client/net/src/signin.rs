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
    /// 协议版本对不上，两边要换成同一版。
    Protocol,
    /// 两边是不同的构建；带上服务端的构建标记。
    Build(String),
    /// 连不上，或服务端没开账号登录。
    Unreachable(String),
    /// 服务器公钥和记住的不一样。
    ServerChanged,
    /// 记住的登录凭证被服务端拒绝。
    Expired,
    /// 账号或密码等被拒。
    Rejected(AuthError),
}

fn classify(kind: Option<RequestError>, error: impl std::fmt::Display) -> SignInError {
    if kind == Some(RequestError::Incompatible) {
        return SignInError::Protocol;
    }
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
pub fn server_fingerprint(addr: SocketAddr, mode: Mode) -> Result<String, SignInError> {
    block_on(mw_network::observe_fingerprint(addr, mode))?
        .map_err(|e| classify(RequestError::of(&e), e))
}

/// 注册或登录，返回 32 字节登录凭证。
pub fn sign_in(
    addr: SocketAddr,
    mode: Mode,
    pin: &str,
    request: &Request<'_>,
) -> Result<[u8; 32], SignInError> {
    // 认证请求本身不带凭证，这里的全零票据不会被发送。
    let client = LiveClient::new(addr, Trust::Pinned(pin.to_owned()), [0; 32]);
    let reply = block_on(client.authenticate(mode, request))?;
    reply
        .map_err(|e| classify(RequestError::of(&e), e))?
        .map(|session| session.token)
        .map_err(SignInError::Rejected)
}

/// 提交号一段相同就算同一版；任一边是本地编译（空）时不比。
fn same_build(client: &str, server: &str) -> bool {
    let commit = |build: &str| build.rsplit('-').next().unwrap_or_default().to_owned();
    client.is_empty() || server.is_empty() || commit(client) == commit(server)
}

/// 进服前核对两边是不是同一版。`client` 是本机构建标记。
pub fn check_build(
    addr: SocketAddr,
    mode: Mode,
    pin: &str,
    client: &str,
) -> Result<(), SignInError> {
    let live = LiveClient::new(addr, Trust::Pinned(pin.to_owned()), [0; 32]);
    let server =
        block_on(live.server_build(mode))?.map_err(|e| classify(RequestError::of(&e), e))?;
    if same_build(client, &server) {
        Ok(())
    } else {
        Err(SignInError::Build(server))
    }
}

/// 记住的凭证是否还能进服。
pub fn check_token(
    addr: SocketAddr,
    mode: Mode,
    pin: &str,
    token: [u8; 32],
) -> Result<(), SignInError> {
    let client = LiveClient::new(addr, Trust::Pinned(pin.to_owned()), token);
    let reply = block_on(client.fetch_requirements(mode, None))?;
    reply.map(|_| ()).map_err(|error| {
        if RequestError::of(&error) == Some(RequestError::Rejected) {
            SignInError::Expired
        } else {
            classify(RequestError::of(&error), error)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::same_build;

    #[test]
    fn builds_match_by_commit_and_local_builds_are_not_compared() {
        assert!(same_build("20261222-aaaa1111", "20261223-aaaa1111"));
        assert!(!same_build("20261222-aaaa1111", "20261222-bbbb2222"));
        assert!(same_build("", "20261222-bbbb2222"));
        assert!(same_build("20261222-aaaa1111", ""));
    }
}
