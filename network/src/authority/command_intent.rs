//! 意图命令的编码：标签 19，之后依次是系统、动作、参数三段，每段 `u8` 长度加 UTF-8。

use super::command::AuthorityCommand;
use anyhow::{ensure, Context, Result};
use mw_packs::MAX_INTENT_FIELD;

impl AuthorityCommand {
    /// 只在意图命令上调用。字段超长时报错。
    pub(super) fn encode_intent(&self) -> Result<Vec<u8>> {
        let Self::Intent { system, verb, arg } = self else {
            anyhow::bail!("not an intent command");
        };
        let mut out = vec![19];
        for field in [system, verb, arg] {
            ensure!(field.len() <= MAX_INTENT_FIELD, "intent field too long");
            out.push(u8::try_from(field.len()).context("intent field too long")?);
            out.extend_from_slice(field.as_bytes());
        }
        Ok(out)
    }

    /// 解码标签 19 的载荷（不含标签），拒绝超长与多余字节。
    pub(super) fn decode_intent(mut input: &[u8]) -> Result<Self> {
        let mut next = || -> Result<String> {
            let (&len, rest) = input.split_first().context("truncated intent")?;
            let len = usize::from(len);
            ensure!(
                len <= MAX_INTENT_FIELD && rest.len() >= len,
                "bad intent field"
            );
            let (field, rest) = rest.split_at(len);
            input = rest;
            Ok(std::str::from_utf8(field)?.to_owned())
        };
        let (system, verb, arg) = (next()?, next()?, next()?);
        ensure!(input.is_empty(), "bad intent command length");
        Ok(Self::Intent { system, verb, arg })
    }
}
