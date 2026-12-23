//! `mw-mcp` 标准输入输出入口。

use std::io::{BufRead, Write};

fn main() {
    let mut server = mw_mcp::rpc::Server::new();
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        for reply in server.handle_line(&line) {
            if writeln!(out, "{reply}").and_then(|_| out.flush()).is_err() {
                server.manager.shutdown_all();
                return;
            }
        }
    }
    server.manager.shutdown_all();
}
