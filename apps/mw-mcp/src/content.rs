//! MCP 工具应答内容组装与 Base64 编码。
//!
//! 不引入外部编码库，提供标准的 RFC 4648 Base64 编码，并在应答 JSON 对象包含
//! `.png` 路径时附加 `image` 内容块。协商版本不低于 `2025-06-18` 且结果为 JSON
//! 对象时，同时写入 `structuredContent`。

use serde_json::{json, Value};
use std::path::Path;

const B64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// 按标准 Base64 编码任意字节切片。
pub fn base64_encode(input: &[u8]) -> String {
    if input.is_empty() {
        return String::new();
    }
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
        let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(B64_TABLE[((n >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64_TABLE[((n >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(B64_TABLE[(n & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// 判断协商后的 MCP 协议版本是否支持 `structuredContent`。
pub fn supports_structured(protocol_version: &str) -> bool {
    protocol_version >= "2025-06-18"
}

/// 根据工具执行结果构造 MCP `tools/call` 的 `result` 对象。
pub fn build_call_result(
    result: Result<Value, String>,
    include_structured: bool,
    attach_png: bool,
) -> Value {
    match result {
        Err(message) => json!({
            "content": [{"type": "text", "text": message}],
            "isError": true,
        }),
        Ok(value) => {
            let text = serde_json::to_string_pretty(&value).unwrap_or_default();
            let mut content = vec![json!({"type": "text", "text": text})];
            if attach_png {
                if let Some(path) = value.get("path").and_then(Value::as_str) {
                    if is_png_path(path) {
                        match std::fs::read(path) {
                            Ok(bytes) => content.push(json!({
                                "type": "image",
                                "data": base64_encode(&bytes),
                                "mimeType": "image/png",
                            })),
                            Err(e) => content.push(json!({
                                "type": "text",
                                "text": format!("未能读取截图文件 {path}：{e}"),
                            })),
                        }
                    }
                }
            }
            let mut res = json!({
                "content": content,
                "isError": false,
            });
            if include_structured && value.is_object() {
                res["structuredContent"] = value;
            }
            res
        }
    }
}

fn is_png_path(path: &str) -> bool {
    Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("png"))
}
