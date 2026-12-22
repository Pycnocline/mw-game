//! 联机中继的协议和状态。开服的机器没有公网 IP 时，由它主动连出到中继，玩家连中继的
//! 某个端口，数据报原样转给开服机器。中继不解密：TLS 仍在玩家和游戏服务端之间。
//!
//! 本包不开套接字、不开线程、不读时钟。时间由调用方按毫秒传入，收到的数据报喂进来，
//! 要发的数据报作为返回值拿走。读写套接字的程序是 `mw-relayd`。
#![warn(missing_docs)]

mod agent;
mod relay;
mod wire;

pub use agent::{random_room, Agent, AgentEvent};
pub use relay::{Outbound, Relay, RelayConfig, CONTROL};
pub use wire::{decode, encode, Message, Refusal, DATA_OVERHEAD};
