//! 程序盘里存的调度程序：一个调度节点的模块配置，写成可重放的设置行。
//!
//! 程序是纯文本（UTF-8），第一行是 `mw-route-program 1`，其后每行一条
//! [`route_op`](crate::route_op) 里的 `route:kits:` 或 `route:add:` 设置，物品用登记键而不是编号，
//! 所以换存档、换服务器也能读。下单和 `del`、`clear` 不进程序：下单是一次性的，
//! 载入时由 [`decode_program`] 在最前面补一条 `route:clear`，让载入结果只取决于程序本身。
//! 行数和总长有上限，超出或有任何一行读不懂都整盘拒绝，不会装一半。

use crate::route_op::{parse_route, RouteOp};

/// 程序盘的附加数据键，值为 [`encode_program`] 的完整字节。
pub const PROGRAM_KEY: &str = "route.program";
/// 第一行的版本标记。
pub const PROGRAM_MAGIC: &str = "mw-route-program 1";
/// 程序最多几行设置（扩位件 2 个加上限内的模块位）。
pub const PROGRAM_LINES_MAX: usize = 64;
/// 程序最长字节数。
pub const PROGRAM_BYTES_MAX: usize = 4096;

/// 把节点回显的设置行编成程序盘内容，只留扩位件和模块行。
pub fn encode_program(config: &[String]) -> Vec<u8> {
    let mut out = String::from(PROGRAM_MAGIC);
    for line in config {
        if matches!(parse_route(line), Some(RouteOp::Kits(_) | RouteOp::Add(_))) {
            out.push('\n');
            out.push_str(line);
        }
    }
    out.into_bytes()
}

/// 读出程序盘内容，得到要依次发给节点的设置行（第一条是 `route:clear`）。
/// 版本不对、过长、行数太多或任何一行不是扩位件/模块设置都是 `None`。
pub fn decode_program(bytes: &[u8]) -> Option<Vec<String>> {
    if bytes.len() > PROGRAM_BYTES_MAX {
        return None;
    }
    let text = std::str::from_utf8(bytes).ok()?;
    let mut lines = text.split('\n');
    if lines.next()? != PROGRAM_MAGIC {
        return None;
    }
    let body: Vec<&str> = lines.collect();
    if body.len() > PROGRAM_LINES_MAX {
        return None;
    }
    let mut out = vec![format!("{}clear", crate::route_op::ROUTE_PREFIX)];
    for line in body {
        match parse_route(line)? {
            RouteOp::Kits(_) | RouteOp::Add(_) => out.push(line.to_owned()),
            _ => return None,
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> Vec<String> {
        [
            "route:kits:1",
            "route:add:maintain:copper_dust:12",
            "route:add:supply:*:0",
            "route:order:copper_dust:5",
        ]
        .map(String::from)
        .to_vec()
    }

    #[test]
    fn encode_keeps_modules_and_drops_orders() {
        let bytes = encode_program(&cfg());
        let text = String::from_utf8(bytes).unwrap();
        // 手算：魔数一行，加扩位件一行和两条模块行，下单那行不在。
        assert_eq!(
            text,
            "mw-route-program 1\nroute:kits:1\nroute:add:maintain:copper_dust:12\nroute:add:supply:*:0"
        );
    }

    #[test]
    fn decode_starts_with_clear_and_round_trips() {
        let lines = decode_program(&encode_program(&cfg())).unwrap();
        assert_eq!(
            lines,
            [
                "route:clear",
                "route:kits:1",
                "route:add:maintain:copper_dust:12",
                "route:add:supply:*:0"
            ]
        );
        // 再编再读结果不变。
        assert_eq!(decode_program(&encode_program(&lines)).unwrap(), lines);
    }

    #[test]
    fn blank_program_is_just_clear() {
        let lines = decode_program(PROGRAM_MAGIC.as_bytes()).unwrap();
        assert_eq!(lines, ["route:clear"]);
    }

    #[test]
    fn bad_programs_are_rejected_whole() {
        assert!(decode_program(b"").is_none());
        assert!(decode_program(b"mw-route-program 2\nroute:add:desk").is_none());
        assert!(decode_program(b"mw-route-program 1\nroute:add:desk\nroute:bogus").is_none());
        // 下单、清空、拆模块不能藏在程序里。
        assert!(decode_program(b"mw-route-program 1\nroute:order:x:5").is_none());
        assert!(decode_program(b"mw-route-program 1\nroute:clear").is_none());
        assert!(decode_program(b"mw-route-program 1\nroute:del:0").is_none());
        assert!(decode_program(&[0xff, 0xfe]).is_none());
    }

    #[test]
    fn size_limits() {
        let mut ok = String::from(PROGRAM_MAGIC);
        for _ in 0..PROGRAM_LINES_MAX {
            ok.push_str("\nroute:add:sweep");
        }
        assert!(decode_program(ok.as_bytes()).is_some());
        ok.push_str("\nroute:add:sweep");
        assert!(decode_program(ok.as_bytes()).is_none());
        let long = format!("{PROGRAM_MAGIC}\n{}", "x".repeat(PROGRAM_BYTES_MAX));
        assert!(decode_program(long.as_bytes()).is_none());
    }
}
