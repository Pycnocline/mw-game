//! MCP（模型上下文协议）服务：把游戏内探针的遥测数据与代理控制工具交给 AI。
//!
//! 在标准输入输出上按行收发 JSON-RPC 2.0。支持只读性能分析、动态代理控制工具映射，
//! 以及无头/桌面代理进程的生命周期管理。本包不认识游戏内部，只认识探针协议。

pub mod agent;
pub mod batch;
pub mod content;
pub mod launch;
pub mod process;
pub mod rpc;
pub mod server;
pub mod tools;
