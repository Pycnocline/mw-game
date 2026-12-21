//! 多用扳手（`base:wrench`，与物流的 `base:tool_wrench` 物流扳手并存）：右键旋转；潜行右键预览拆卸，确认时重新检查目标身份、版本与权限；拆下的设备保留六面设置。

/// 水平朝向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Facing {
    /// 北。
    North,
    /// 东。
    East,
    /// 南。
    South,
    /// 西。
    West,
}

/// 右键旋转：顺时针转 90 度（北、东、南、西）。
pub fn rotate(f: Facing) -> Facing {
    match f {
        Facing::North => Facing::East,
        Facing::East => Facing::South,
        Facing::South => Facing::West,
        Facing::West => Facing::North,
    }
}

/// 拆卸目标的身份与版本。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    /// 设备身份。
    pub id: u64,
    /// 设备版本，设备被改动后递增。
    pub version: u32,
}

/// 拆卸失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DismantleError {
    /// 预览之后目标换成了别的设备。
    IdentityChanged,
    /// 预览之后目标被改动过。
    VersionChanged,
    /// 没有拆卸权限。
    NoPermission,
}

/// 拆下的设备：保留六个面的设置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dismantled {
    /// 六面设置，顺序由调用方约定，原样保留。
    pub faces: [u8; 6],
}

/// 确认拆卸：按身份、版本、权限的顺序重新检查 `preview`（预览时的目标）与 `now`（当前目标），
/// 通过后返回带原六面设置的设备。
pub fn confirm_dismantle(
    preview: Target,
    now: Target,
    permitted: bool,
    faces: [u8; 6],
) -> Result<Dismantled, DismantleError> {
    if preview.id != now.id {
        Err(DismantleError::IdentityChanged)
    } else if preview.version != now.version {
        Err(DismantleError::VersionChanged)
    } else if !permitted {
        Err(DismantleError::NoPermission)
    } else {
        Ok(Dismantled { faces })
    }
}
