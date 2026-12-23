//! 代文件的命名规则与受管文件白名单，含维度命名空间。
//!
//! 主维度 [`MAIN_DIM`] 保留现有磁盘名；其他维度的文件名多一段 `FileSlug`。slug 与域名都不含 `.`，
//! 坐标是整数，所以两种名字按字段数即可区分，同一代号下不同维度的同坐标区域也不会重名。

use mw_coord::Coord;

/// 区域坐标，与 `region::RegionPos` 一致（三维）。
pub type Pos3 = [Coord; 3];

/// 主维度的 `FileSlug`。主维度的文件沿用没有维度成分的旧名字。
pub const MAIN_DIM: &str = "base-overworld";

/// `FileSlug` 是否合法：`<命名空间>-<名称>`，两段都非空且只含 `[a-z0-9_]`，恰好一个 `-`。
/// 它是 `DimensionId`（`命名空间:名称`）把 `:` 换成 `-` 的结果，所以不含 `.`，映射是单射。
/// 清单解析、事务提交、文件命名和孤儿回收都用这一个函数。
pub fn valid_slug(s: &str) -> bool {
    let part = |p: &str| {
        !p.is_empty()
            && p.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    };
    s.split_once('-')
        .is_some_and(|(ns, name)| part(ns) && part(name))
}

/// 域名是否合法：同 slug 再允许 `_`。
pub(crate) fn valid_domain(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

pub(crate) fn is_main(dim: &str) -> bool {
    dim == MAIN_DIM
}

pub(crate) fn manifest_name(n: u64) -> String {
    format!("save.{n}.manifest")
}

pub(crate) fn meta_name(n: u64) -> String {
    format!("world.{n}.txt")
}

pub(crate) fn region_name(dim: &str, r: Pos3, n: u64) -> String {
    let slug = if is_main(dim) {
        String::new()
    } else {
        format!("{dim}.")
    };
    format!("r.{slug}{}.{}.{}.{n}.mwr", r[0], r[1], r[2])
}

pub(crate) fn region_delta_name(dim: &str, r: Pos3, n: u64) -> String {
    let slug = if is_main(dim) {
        String::new()
    } else {
        format!("{dim}.")
    };
    format!("r.{slug}{}.{}.{}.{n}.mwd", r[0], r[1], r[2])
}

pub(crate) fn domain_name(dim: &str, domain: &str, n: u64) -> String {
    if is_main(dim) {
        format!("state.{domain}.{n}.mws")
    } else {
        format!("state.{dim}.{domain}.{n}.mws")
    }
}

/// 解析 `save.<N>.manifest` 的代号。
pub(crate) fn parse_manifest(name: &str) -> Option<u64> {
    name.strip_prefix("save.")?
        .strip_suffix(".manifest")?
        .parse()
        .ok()
}

/// 名字是否属于存档管线管理（只有这些文件允许被回收或清理）。
///
/// 不在白名单里的文件（桌面端侧车文件、玩家自己放的文件，包括地图的 `map.<rx>.<rz>.bin`、`map.<slug>.<rx>.<rz>.bin`）一律不碰。
pub fn is_managed(name: &str) -> bool {
    let base = name.strip_suffix(".tmp").unwrap_or(name);
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let int = |s: &str| digits(s.strip_prefix('-').unwrap_or(s));
    if let Some(n) = base
        .strip_prefix("save.")
        .and_then(|r| r.strip_suffix(".manifest"))
    {
        return digits(n);
    }
    if let Some(n) = base
        .strip_prefix("world.")
        .and_then(|r| r.strip_suffix(".txt"))
    {
        return digits(n);
    }
    if let Some(r) = base
        .strip_prefix("r.")
        .and_then(|r| r.strip_suffix(".mwr").or_else(|| r.strip_suffix(".mwd")))
    {
        let p: Vec<&str> = r.split('.').collect();
        return match p.len() {
            4 => p[..3].iter().all(|x| int(x)) && digits(p[3]),
            5 => valid_slug(p[0]) && p[1..4].iter().all(|x| int(x)) && digits(p[4]),
            _ => false,
        };
    }
    if let Some(r) = base
        .strip_prefix("state.")
        .and_then(|r| r.strip_suffix(".mws"))
    {
        let p: Vec<&str> = r.split('.').collect();
        return match p.len() {
            2 => valid_domain(p[0]) && digits(p[1]),
            3 => valid_slug(p[0]) && valid_domain(p[1]) && digits(p[2]),
            _ => false,
        };
    }
    false
}
