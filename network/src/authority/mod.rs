//! 实时权威服务端内核、幂等命令协议与无图形客户端连接库。
#![deny(missing_docs)]

mod boundary;
mod client;
mod command;
mod exec;
mod grants;
mod pool;
mod publish;
mod queue;
mod roster;
mod service;
mod state;
mod terrain;

pub use client::LiveClient;
pub(crate) use command::CMD_REQUEST;
pub use command::{AuthorityCommand, CommandReceipt};
pub use grants::{hash_ticket, AuthorityGrants, TicketDigest};
pub(crate) use roster::ROSTER_REQUEST;
pub use roster::{RosterSnapshot, MAX_ROSTER_PLAYERS};
pub use service::{AuthorityConfig, AuthorityService};
pub use terrain::{TerrainModule, TerrainSnapshot, TerrainSystem, TERRAIN_ID};
