//! 直插方块的设置文本：走 [`crate::Kind::Configure`]，文本是 `inline:` 开头的一行。
//!
//! - `inline:allow:<键,键>` 白名单，空名单放行全部（过滤、调节、分配之外的直插方块不用）
//! - `inline:count:<键>:<件数>` 调节方块每次放行该物品的件数，0 取消
//! - `inline:share:<份,份>` 分配方块各出口的份额，每个 1 至 16，按出口面序排列

/// 直插设置的前缀。
pub const INLINE_PREFIX: &str = "inline:";

/// 要改的设置。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InlineWant<'a> {
    /// 换掉白名单。
    Allow(Vec<&'a str>),
    /// 设一种物品每次的件数。
    Count(&'a str, u32),
    /// 设各出口份额。
    Share(Vec<u8>),
}

/// 一条设置的文本。
pub fn inline_item(want: &InlineWant<'_>) -> String {
    match want {
        InlineWant::Allow(keys) => format!("{INLINE_PREFIX}allow:{}", keys.join(",")),
        InlineWant::Count(key, n) => format!("{INLINE_PREFIX}count:{key}:{n}"),
        InlineWant::Share(shares) => {
            let list: Vec<String> = shares.iter().map(u8::to_string).collect();
            format!("{INLINE_PREFIX}share:{}", list.join(","))
        }
    }
}

/// 解析设置文本；不是直插设置返回 `None`。
pub fn parse_inline(spec: &str) -> Option<InlineWant<'_>> {
    let (kind, rest) = spec.strip_prefix(INLINE_PREFIX)?.split_once(':')?;
    match kind {
        "allow" => Some(InlineWant::Allow(
            rest.split(',').filter(|k| !k.is_empty()).collect(),
        )),
        "count" => {
            // 物品键可能带 `base:`，件数在最后一段。
            let (key, n) = rest.rsplit_once(':')?;
            Some(InlineWant::Count(key, n.parse().ok()?))
        }
        "share" => rest
            .split(',')
            .map(|s| s.parse().ok())
            .collect::<Option<Vec<u8>>>()
            .map(InlineWant::Share),
        _ => None,
    }
}
