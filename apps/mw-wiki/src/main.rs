//! 用法：`mw-wiki <输出目录>`，在目录里写出完整的静态百科：`data.js` 加上页面文件。
//! 通常输出到 `target/wiki`，整个目录可直接用浏览器打开或随发版打包。
fn main() {
    let Some(dir) = std::env::args().nth(1) else {
        eprintln!("用法：mw-wiki <输出目录>");
        std::process::exit(2);
    };
    let data = mw_wiki::default_export().unwrap_or_else(|e| {
        eprintln!("导出失败：{e}");
        std::process::exit(1);
    });
    if let Err(e) = mw_wiki::write_site(std::path::Path::new(&dir), &data) {
        eprintln!("写入 {dir} 失败：{e}");
        std::process::exit(1);
    }
    println!("已写入 {dir}/index.html");
}
