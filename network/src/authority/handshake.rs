//! 联机进服前的必需玩法包清单握手编解码。区分必需规则包与纯外观本地资源包。

use anyhow::{bail, ensure, Context, Result};
use mw_runtime::{PackRequirements, RequirementMismatch, SemVer};
use mw_save::{Reader, Writer};

/// 玩法包与底座版本握手请求标签（走现有 `mw/2` 逻辑帧，同时支持 QUIC 与 TCP）。
pub(crate) const REQUIREMENTS_REQUEST: &[u8; 4] = b"MWR1";
/// 握手请求中必需玩法包清单载荷的最大字节数。
pub(crate) const MAX_HANDSHAKE_LEN: usize = 4096;
/// 握手请求中可选本地纯外观资源包描述的最大字节数。
pub(crate) const MAX_APPEARANCE_LEN: usize = 256;

/// 服务端对客户端必需玩法包清单握手的回复。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HandshakeReply {
    /// 必需包清单、顺序、底座版本与摘要全部匹配，允许进入世界。
    Accepted {
        /// 服务端权威必需玩法包清单。
        server: PackRequirements,
    },
    /// 必需内容不一致，拒绝进入世界并返回结构化原因。
    Rejected {
        /// 具体不一致原因。
        mismatch: RequirementMismatch,
        /// 服务端权威必需玩法包清单，便于客户端提示或按权威清单核对。
        server: PackRequirements,
    },
}

/// 编码 `MWR1` 握手请求（包含票据、客户端必需包清单与可选纯外观包标识）。
pub(crate) fn encode_request(
    ticket: &[u8; 32],
    local: &PackRequirements,
    appearance_pack: Option<&str>,
) -> Result<Vec<u8>> {
    let local_bytes = local.to_bytes();
    ensure!(
        !local_bytes.is_empty() && local_bytes.len() <= MAX_HANDSHAKE_LEN,
        "handshake requirements payload out of bounds"
    );
    let app_bytes = appearance_pack.unwrap_or("").as_bytes();
    ensure!(
        app_bytes.len() <= MAX_APPEARANCE_LEN,
        "appearance pack identifier too long"
    );
    let mut out = Vec::with_capacity(
        REQUIREMENTS_REQUEST.len() + 32 + 4 + local_bytes.len() + 2 + app_bytes.len(),
    );
    out.extend_from_slice(REQUIREMENTS_REQUEST);
    out.extend_from_slice(ticket);
    out.extend_from_slice(&(local_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&local_bytes);
    out.extend_from_slice(&(app_bytes.len() as u16).to_le_bytes());
    out.extend_from_slice(app_bytes);
    Ok(out)
}

impl HandshakeReply {
    /// 编码为带长度前缀的小端字节序列，拒绝越界载荷。
    pub fn encode(&self) -> Result<Vec<u8>> {
        let mut w = Writer::new();
        match self {
            Self::Accepted { server } => {
                w.u8(1);
                w.bytes(&server.to_bytes());
            }
            Self::Rejected { mismatch, server } => {
                w.u8(2);
                encode_mismatch(&mut w, mismatch);
                w.bytes(&server.to_bytes());
            }
        }
        let body = w.finish();
        ensure!(
            body.len() <= MAX_HANDSHAKE_LEN * 2,
            "handshake reply too large"
        );
        let mut out = Vec::with_capacity(4 + body.len());
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&body);
        Ok(out)
    }

    /// 从不带长度前缀的回复体解码并拒绝未知标记、摘要损坏或尾随字节。
    pub fn decode(body: &[u8]) -> Result<Self> {
        let mut r = Reader::new(body);
        let tag = r.u8().map_err(|e| anyhow::anyhow!(e))?;
        let reply = match tag {
            1 => {
                let bytes = r.bytes().map_err(|e| anyhow::anyhow!(e))?;
                let server = PackRequirements::from_bytes(bytes).map_err(|e| anyhow::anyhow!(e))?;
                Self::Accepted { server }
            }
            2 => {
                let mismatch = decode_mismatch(&mut r)?;
                let bytes = r.bytes().map_err(|e| anyhow::anyhow!(e))?;
                let server = PackRequirements::from_bytes(bytes).map_err(|e| anyhow::anyhow!(e))?;
                Self::Rejected { mismatch, server }
            }
            other => bail!("unknown handshake reply tag {other}"),
        };
        ensure!(r.is_empty(), "trailing bytes in handshake reply");
        Ok(reply)
    }

    /// 返回服务端权威必需玩法包清单。
    pub fn server_requirements(&self) -> &PackRequirements {
        match self {
            Self::Accepted { server } | Self::Rejected { server, .. } => server,
        }
    }

    /// 核对服务端回复确实允许 `local` 进入世界（防御性二次复核）。
    pub fn verify_for_entry(
        &self,
        local: &PackRequirements,
    ) -> Result<&PackRequirements, RequirementMismatch> {
        match self {
            Self::Accepted { server } => {
                server.verify_client(local)?;
                Ok(server)
            }
            Self::Rejected { mismatch, .. } => Err(mismatch.clone()),
        }
    }
}

fn write_ver(w: &mut Writer, v: SemVer) {
    w.u32(v.major).u32(v.minor).u32(v.patch);
}

fn read_ver(r: &mut Reader<'_>) -> Result<SemVer> {
    Ok(SemVer::new(
        r.u32().map_err(|e| anyhow::anyhow!(e))?,
        r.u32().map_err(|e| anyhow::anyhow!(e))?,
        r.u32().map_err(|e| anyhow::anyhow!(e))?,
    ))
}

fn encode_mismatch(w: &mut Writer, mismatch: &RequirementMismatch) {
    match mismatch {
        RequirementMismatch::EngineVersion { expected, actual } => {
            w.u8(1);
            write_ver(w, *expected);
            write_ver(w, *actual);
        }
        RequirementMismatch::MissingPack { id, expected } => {
            w.u8(2).str(id);
            write_ver(w, *expected);
        }
        RequirementMismatch::UnexpectedPack { id, actual } => {
            w.u8(3).str(id);
            write_ver(w, *actual);
        }
        RequirementMismatch::VersionMismatch {
            id,
            expected,
            actual,
        } => {
            w.u8(4).str(id);
            write_ver(w, *expected);
            write_ver(w, *actual);
        }
        RequirementMismatch::OrderMismatch { expected, actual } => {
            w.u8(5).u32(expected.len() as u32);
            for id in expected {
                w.str(id);
            }
            w.u32(actual.len() as u32);
            for id in actual {
                w.str(id);
            }
        }
        RequirementMismatch::DigestMismatch { expected, actual } => {
            w.u8(6);
            w.bytes(expected).bytes(actual);
        }
    }
}

fn read_id_list(r: &mut Reader<'_>) -> Result<Vec<String>> {
    let n = r.u32().map_err(|e| anyhow::anyhow!(e))? as usize;
    ensure!(n <= 256, "order mismatch list too large");
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push(r.str().map_err(|e| anyhow::anyhow!(e))?.to_owned());
    }
    Ok(out)
}

fn decode_mismatch(r: &mut Reader<'_>) -> Result<RequirementMismatch> {
    let tag = r.u8().map_err(|e| anyhow::anyhow!(e))?;
    Ok(match tag {
        1 => RequirementMismatch::EngineVersion {
            expected: read_ver(r)?,
            actual: read_ver(r)?,
        },
        2 => RequirementMismatch::MissingPack {
            id: r.str().map_err(|e| anyhow::anyhow!(e))?.to_owned(),
            expected: read_ver(r)?,
        },
        3 => RequirementMismatch::UnexpectedPack {
            id: r.str().map_err(|e| anyhow::anyhow!(e))?.to_owned(),
            actual: read_ver(r)?,
        },
        4 => RequirementMismatch::VersionMismatch {
            id: r.str().map_err(|e| anyhow::anyhow!(e))?.to_owned(),
            expected: read_ver(r)?,
            actual: read_ver(r)?,
        },
        5 => RequirementMismatch::OrderMismatch {
            expected: read_id_list(r)?,
            actual: read_id_list(r)?,
        },
        6 => {
            let expected: [u8; 32] = r
                .bytes()
                .map_err(|e| anyhow::anyhow!(e))?
                .try_into()
                .context("bad expected digest length")?;
            let actual: [u8; 32] = r
                .bytes()
                .map_err(|e| anyhow::anyhow!(e))?
                .try_into()
                .context("bad actual digest length")?;
            RequirementMismatch::DigestMismatch { expected, actual }
        }
        other => bail!("unknown mismatch tag {other}"),
    })
}
