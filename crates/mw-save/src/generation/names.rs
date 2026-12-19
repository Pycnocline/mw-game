//! 代文件的命名规则与受管文件白名单。

/// 区域坐标，与 `region::RegionPos` 一致（三维）。
pub type Pos3 = [i32; 3];

pub(crate) fn manifest_name(n: u64) -> String {
    format!("save.{n}.manifest")
}

pub(crate) fn meta_name(n: u64) -> String {
    format!("world.{n}.txt")
}

pub(crate) fn region_name(r: Pos3, n: u64) -> String {
    format!("r.{}.{}.{}.{n}.mwr", r[0], r[1], r[2])
}

pub(crate) fn domain_name(domain: &str, n: u64) -> String {
    format!("state.{domain}.{n}.mws")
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
/// 不在白名单里的文件（桌面端侧车文件、玩家自己放的文件）一律不碰。
pub fn is_managed(name: &str) -> bool {
    let base = name.strip_suffix(".tmp").unwrap_or(name);
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let int = |s: &str| {
        s.strip_prefix('-')
            .unwrap_or(s)
            .bytes()
            .all(|b| b.is_ascii_digit())
            && !s.is_empty()
            && s != "-"
    };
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
    if let Some(r) = base.strip_prefix("r.").and_then(|r| r.strip_suffix(".mwr")) {
        let parts: Vec<&str> = r.split('.').collect();
        return parts.len() == 4 && parts[..3].iter().all(|p| int(p)) && digits(parts[3]);
    }
    if let Some(r) = base
        .strip_prefix("state.")
        .and_then(|r| r.strip_suffix(".mws"))
    {
        return r
            .rsplit_once('.')
            .is_some_and(|(d, n)| !d.is_empty() && digits(n));
    }
    false
}
