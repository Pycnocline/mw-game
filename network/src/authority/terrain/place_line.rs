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

/// 解析多行 `place` 命令并校验方块与区块已加载及放置计数未溢出。
pub(super) fn parse_and_check(
    payload: &[u8],
    placements: u64,
    resolve: impl Fn(&str) -> Result<mw_world::BlockId, String>,
    has_chunk: impl Fn(mw_world::ChunkPos) -> bool,
) -> Result<Vec<(i32, i32, i32, &str)>, String> {
    let text = std::str::from_utf8(payload).map_err(|_| "地形命令须为 UTF-8")?;
    let lines = text
        .split('\n')
        .map(parse_place)
        .collect::<Result<Vec<_>, _>>()?;
    for &(x, y, z, name) in &lines {
        resolve(name)?;
        let pos = mw_world::ChunkPos::new(
            x.div_euclid(mw_world::CHUNK_SIZE),
            y.div_euclid(mw_world::CHUNK_SIZE),
            z.div_euclid(mw_world::CHUNK_SIZE),
        );
        if !has_chunk(pos) {
            return Err(format!("区块未加载：{pos:?}"));
        }
    }
    if placements.checked_add(lines.len() as u64).is_none() {
        return Err("放置计数溢出".into());
    }
    Ok(lines)
}
