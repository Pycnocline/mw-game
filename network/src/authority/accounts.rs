//! 账号注册与登录请求（`MWU1`）。这里只做收发与编码，认证规则在 `mw-accounts`。
//!
//! 请求：标记、类型 u8（0 注册，1 登录），再依次是账号名、密码、邀请码，各带 u8 长度。
//! 回复：结果 u8；成功时跟玩家号 u64 与 32 字节登录凭证。

use super::{AuthorityService, LiveClient};
use crate::{limits::REQUEST_DEADLINE, Mode, RequestError};
use anyhow::{anyhow, ensure, Context, Result};
use mw_accounts::{AuthError, Kind, Request, Session};
use mw_session::PlayerId;
use std::sync::LazyLock;
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    sync::Semaphore,
    time::timeout,
};

pub(crate) const ACCOUNT_REQUEST: &[u8; 4] = b"MWZ1";
/// 查服务端的构建标记，回复就是这串文字。进服前客户端拿它和自己的比。
pub(crate) const BUILD_REQUEST: &[u8; 4] = b"MWZ2";

/// 发布包由 `MW_BUILD` 注入，形如 `日期-提交号`；本地编译为空。
pub const BUILD: &str = match option_env!("MW_BUILD") {
    Some(build) => build,
    None => "",
};

/// 同时做慢哈希的请求上限，多出的排队，不占满服务端的核。
static HASHING: LazyLock<Semaphore> = LazyLock::new(|| Semaphore::new(2));

const ERRORS: [AuthError; 8] = [
    AuthError::Credentials,
    AuthError::NameTaken,
    AuthError::BadName,
    AuthError::BadPassword,
    AuthError::Invite,
    AuthError::Locked,
    AuthError::Full,
    AuthError::Storage,
];

async fn field(reader: &mut (impl AsyncRead + Unpin)) -> Result<String> {
    let mut raw = vec![0; usize::from(reader.read_u8().await?)];
    reader.read_exact(&mut raw).await?;
    String::from_utf8(raw).map_err(|_| anyhow!("invalid account request"))
}

impl AuthorityService {
    pub(crate) async fn respond_account(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let directory = self.grants.directory().context("accounts disabled")?;
        let kind = match reader.read_u8().await? {
            0 => Kind::Register,
            1 => Kind::Login,
            _ => return Err(anyhow!("invalid account request")),
        };
        let name = field(reader).await?;
        let password = field(reader).await?;
        let invite = field(reader).await?;
        let _permit = HASHING.acquire().await?;
        let now = self.started.elapsed();
        let result = tokio::task::spawn_blocking(move || {
            let request = Request {
                kind,
                name: &name,
                password: &password,
                invite: &invite,
            };
            directory.authenticate(&request, now)
        })
        .await?;
        Ok(match result {
            Ok(session) => {
                self.grants.welcome(PlayerId(session.player));
                let mut out = vec![0];
                out.extend(session.player.to_le_bytes());
                out.extend(session.token);
                out
            }
            Err(error) => {
                let code = ERRORS.iter().position(|e| *e == error).context("error")?;
                vec![code as u8 + 1]
            }
        })
    }
}

impl LiveClient {
    /// 服务端的构建标记，见 [`BUILD`]。本连接不需要凭证。
    pub async fn server_build(&self, mode: Mode) -> Result<String> {
        let (_, reply) = self.session.request(mode, BUILD_REQUEST).await?;
        let mut data = Vec::new();
        timeout(REQUEST_DEADLINE, reply.take(64).read_to_end(&mut data))
            .await
            .map_err(|_| RequestError::Timeout)??;
        String::from_utf8(data).context("invalid build reply")
    }

    /// 注册或登录。外层错误是网络或服务端问题，内层是账号被拒的原因。
    /// 本连接不需要凭证，可用任意占位票据构造客户端。
    pub async fn authenticate(
        &self,
        mode: Mode,
        request: &Request<'_>,
    ) -> Result<std::result::Result<Session, AuthError>> {
        let mut out = ACCOUNT_REQUEST.to_vec();
        out.push(u8::from(request.kind == Kind::Login));
        for value in [request.name, request.password, request.invite] {
            let len = u8::try_from(value.len()).map_err(|_| anyhow!("account field too long"))?;
            out.push(len);
            out.extend(value.as_bytes());
        }
        let (_, reply) = self.session.request(mode, &out).await?;
        let mut data = Vec::new();
        timeout(REQUEST_DEADLINE, reply.take(42).read_to_end(&mut data))
            .await
            .map_err(|_| RequestError::Timeout)??;
        match data.split_first() {
            Some((0, rest)) => {
                ensure!(rest.len() == 40, "invalid account reply");
                Ok(Ok(Session {
                    player: u64::from_le_bytes(rest[..8].try_into()?),
                    name: request.name.to_owned(),
                    token: rest[8..].try_into()?,
                }))
            }
            Some((code, [])) => ERRORS
                .get(usize::from(*code) - 1)
                .map(|e| Err(*e))
                .context("unknown account reply"),
            _ => Err(anyhow!("invalid account reply")),
        }
    }
}
