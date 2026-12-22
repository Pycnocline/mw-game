//! 着色器源码的离线检查：只解析和校验 WGSL，不需要显卡。
//! 带着色器的包在测试里用它过一遍自己实际拼出的每一份源码；显卡驱动和管线布局的问题查不到。
use std::path::{Path, PathBuf};
use wgpu::naga;

/// 解析并校验一份拼好的源码；出错时返回带行号的原因。
pub fn validate(source: &str) -> Result<(), String> {
    let module = naga::front::wgsl::parse_str(source).map_err(|e| e.emit_to_string(source))?;
    let flags = naga::valid::ValidationFlags::all();
    // 桌面显卡都支持 `pack2x16float` 一类的内置函数，wgpu 建管线时也放行。
    let capabilities = naga::valid::Capabilities::default()
        | naga::valid::Capabilities::SHADER_FLOAT16_IN_FLOAT32
        // 冰和玻璃按颜色透光；不支持的显卡另有一份写法，也在清单里。
        | naga::valid::Capabilities::DUAL_SOURCE_BLENDING;
    naga::valid::Validator::new(flags, capabilities)
        .validate(&module)
        .map_err(|e| e.emit_to_string(source))?;
    Ok(())
}

/// `dir` 下没有出现在任何一份已检查源码里的 `.wgsl` 文件，用来发现漏登记的着色器。
pub fn unlisted(dir: &Path, checked: &[String]) -> std::io::Result<Vec<PathBuf>> {
    let mut missing = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            missing.extend(unlisted(&path, checked)?);
        } else if path.extension().is_some_and(|e| e == "wgsl") {
            let text = std::fs::read_to_string(&path)?.replace('\r', "");
            let found = checked.iter().any(|s| s.replace('\r', "").contains(&text));
            if !found {
                missing.push(path);
            }
        }
    }
    Ok(missing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wrong_constructor_is_reported() {
        let bad = "struct P { a: f32, b: f32 }\nfn f() -> P { return P(1.0); }";
        assert!(validate(bad).is_err());
        assert!(validate("fn f() -> f32 { return 1.0; }").is_ok());
    }
}
