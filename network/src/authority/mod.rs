//! 实时权威服务端内核、幂等命令协议与无图形客户端连接库。
#![deny(missing_docs)]

mod boundary;
mod chat;
mod chat_hub;
mod client;
mod command;
mod dispatch;
mod exec;
mod exec_srv;
mod grants;
mod handshake;
mod packs;
mod pool;
mod publish;
mod queue;
mod respond;
mod roster;
mod service;
mod srv_cmd;
mod srv_cmd_parse;
mod state;
mod terrain;

pub use chat::{
    validate_chat_text, ChatBatch, ChatKind, ChatMessage, ChatSendAck, MAX_CHAT_BYTES,
    MAX_CHAT_HISTORY, MAX_CHAT_POLL,
};
pub(crate) use chat::{CHAT_POLL_REQUEST, CHAT_SEND_REQUEST};
pub use client::LiveClient;
pub(crate) use command::CMD_REQUEST;
pub use command::{AuthorityCommand, CommandReceipt};
pub use grants::{hash_ticket, AuthorityGrants, CommandPerm, TicketDigest};
pub use handshake::HandshakeReply;
pub(crate) use handshake::REQUIREMENTS_REQUEST;
pub use mw_runtime::{
    PackManifest, PackRequirements, RequiredPack, RequirementMismatch, SemVer, ENGINE_VERSION,
};
pub(crate) use roster::ROSTER_REQUEST;
pub use roster::{RosterSnapshot, MAX_ROSTER_PLAYERS};
pub use service::{AuthorityConfig, AuthorityService};
pub(crate) use srv_cmd::SERVER_CMD_REQUEST;
pub use srv_cmd::{
    ServerCommand, ServerCommandOutcome, ServerCommandReceipt, ServerTimeOp, MAX_SERVER_CMD_LEN,
};
pub use terrain::{TerrainModule, TerrainSnapshot, TerrainSystem, TERRAIN_ID};
