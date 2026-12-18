//! MCP（模型上下文协议）服务：把游戏内探针的遥测数据交给 AI 动态分析。
//!
//! 在标准输入输出上按行收发 JSON-RPC 2.0。每次工具调用向游戏进程的只读探针
//! 发一条请求（见 `mw-telemetry::probe`），也可以读取游戏退出时写出的报告文件。
//! 本包不认识游戏内部，只认识探针协议。

pub mod client;
pub mod rpc;
pub mod tools;
