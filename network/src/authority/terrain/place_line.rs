//! 地形放置命令的单行文本解析。

/// 解析 `place x y z 名称`。
pub(super) fn parse_place(line: &str) -> Result<(i32, i32, i32, &str), String> {
    let mut parts = line.split_ascii_whitespace();
    let op = parts.next().ok_or("地形命令不能为空")?;
    if op != "place" {
        return Err(format!("未知地形命令：{op}"));
    }
    let mut coord = |axis: &str| -> Result<i32, String> {
        parts
            .next()
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| format!("缺少或非法坐标 {axis}"))
    };
    let (x, y, z) = (coord("x")?, coord("y")?, coord("z")?);
    let block = parts.next().ok_or("缺少方块名称")?;
    if parts.next().is_some() {
        return Err("地形命令包含多余参数".into());
    }
    Ok((x, y, z, block))
}
