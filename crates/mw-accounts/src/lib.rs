//! 内部测试用的账号密码认证：账号只存在开服机器上，不依赖任何中心服务。
//!
//! 宿主只认 [`Accounts`] 这一个接口。以后换统一认证平台时另写一个实现即可，
//! 联机协议与权限代码不用改。本库只做账号与登录凭证，不碰网络、世界和权限。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod file;
mod secret;
mod store;
mod throttle;

pub use store::{FileAccounts, Policy};

use std::fmt;
use std::time::Duration;

/// 账号玩家号的起点，避开授权文件里手工登记的小编号。
pub const FIRST_PLAYER: u64 = 1_000_000;

/// 一次认证要做的事。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 新建账号并直接登录。
    Register,
    /// 登录已有账号。
    Login,
}

/// 认证请求。密码只在内存里经过，[`fmt::Debug`] 不打印它和邀请码。
pub struct Request<'a> {
    /// 注册还是登录。
    pub kind: Kind,
    /// 账号名，不区分大小写。
    pub name: &'a str,
    /// 明文密码，调用方必须只从加密通道取得。
    pub password: &'a str,
    /// 邀请码；服主没有设置时忽略。
    pub invite: &'a str,
}

impl fmt::Debug for Request<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Request")
            .field("kind", &self.kind)
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// 认证成功的结果。
#[derive(Clone)]
pub struct Session {
    /// 这个账号固定的玩家号，背包和位置按它保存。
    pub player: u64,
    /// 账号名，按注册时的写法。
    pub name: String,
    /// 登录凭证。之后的请求直接带它，客户端保存它而不是密码。
    pub token: [u8; 32],
}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session")
            .field("player", &self.player)
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// 认证失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthError {
    /// 账号不存在或密码不对，两者不区分。
    Credentials,
    /// 注册时账号名已被占用。
    NameTaken,
    /// 账号名不合规：2 到 16 个字母、数字、下划线或连字符。
    BadName,
    /// 密码不合规：6 到 128 个字节。
    BadPassword,
    /// 邀请码缺失或不对。
    Invite,
    /// 失败次数过多，稍后再试。
    Locked,
    /// 账号数量已满。
    Full,
    /// 服务端无法保存账号。
    Storage,
}

impl fmt::Display for AuthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Credentials => "wrong account or password",
            Self::NameTaken => "account name taken",
            Self::BadName => "invalid account name",
            Self::BadPassword => "invalid password length",
            Self::Invite => "invite code required",
            Self::Locked => "too many attempts",
            Self::Full => "account limit reached",
            Self::Storage => "cannot save account",
        })
    }
}

impl std::error::Error for AuthError {}

/// 宿主与认证实现之间的全部接口。
pub trait Accounts: Send + Sync {
    /// 注册或登录。`now` 是宿主启动以来的单调时间，只用于限速。
    /// 可能耗时数百毫秒（慢哈希），异步宿主应放到阻塞线程上。
    fn authenticate(&self, request: &Request<'_>, now: Duration) -> Result<Session, AuthError>;
    /// 按登录凭证的 SHA-256 摘要找玩家号；凭证已作废时返回 `None`。
    fn resolve(&self, token_sha256: &[u8; 32]) -> Option<u64>;
    /// 这个玩家号是不是本认证实现里的账号。
    fn is_member(&self, player: u64) -> bool;
    /// 全部账号的玩家号。
    fn members(&self) -> Vec<u64>;
    /// 玩家号对应的账号名。
    fn name_of(&self, player: u64) -> Option<String>;
}
