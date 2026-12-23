//! 进程内的那一端：请求直接交给本进程的分发器，不经过套接字、加密和连接限额。
//! 每名玩家的命令限速在权威服务里，照样生效。
use super::Reply;
use crate::{error::RequestError, limits::REQUEST_DEADLINE, serve::Handlers};
use anyhow::Result;
use std::{io::Cursor, sync::Arc};
use tokio::time::timeout;

pub(super) struct Local(Arc<Handlers>);

impl Local {
    pub(super) fn new(handlers: Arc<Handlers>) -> Self {
        Self(handlers)
    }

    /// 错误按远端会看到的状态归类，上层的重试与核账规则因此不用分两套。
    pub(super) async fn ask(&self, query: &[u8]) -> Result<Reply> {
        let mut reader = query;
        match timeout(REQUEST_DEADLINE, self.0.reply(&mut reader)).await {
            Ok(Ok(body)) => Ok(Reply::Buf(Cursor::new(body.into_vec()))),
            Ok(Err(error)) => {
                // 原因在远端只留在服务端；这里两边是同一个程序，一并带上方便查错。
                let kind = RequestError::of(&error).unwrap_or(RequestError::Rejected);
                Err(anyhow::Error::new(kind).context(format!("{error:#}")))
            }
            Err(_) => Err(RequestError::Timeout.into()),
        }
    }
}

#[cfg(test)]
mod tests;
