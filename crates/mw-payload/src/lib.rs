//! 方块实体与物品之间搬运内容的接口：箱子拆下来带着里面的东西，放下去再还原。
//!
//! 本 crate 不认识物品、方块和世界，只规定三件事：
//!
//! 1. [`Payload`]：一份带域名和版本号的字节块，存在物品堆的附加数据里（见 `mw-items`）。
//! 2. [`BlockEntityPayload`]：方块实体（箱子、机器、储罐……）实现的导出/导入接口。
//! 3. [`ItemKeys`]：物品运行期编号与稳定键名互转。**载荷里一律写键名，不写编号**，
//!    因为编号在不同存档、不同模组组合下会变，键名不会。
//!
//! 各域自己决定载荷里放什么、怎么编码，用 [`Writer`] 和 [`Reader`] 即可；
//! 改编码就给版本号加一，导入时按版本号分别处理旧数据。

#![warn(missing_docs)]

mod codec;

pub use codec::{Reader, Writer};

/// 一份载荷的字节数上限。超过的导出会被拒绝，免得一个箱子把存档撑爆。
pub const MAX_BYTES: usize = 64 * 1024;

/// 导入导出出错的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PayloadError {
    /// 字节读到一半没了。
    Truncated,
    /// 版本号比当前代码认识的新（来自更新的游戏版本），宿主应当原样保留不动。
    UnknownVersion(u8),
    /// 载荷里有这个宿主放不下或不认识的东西，附原因。
    Invalid(String),
    /// 载荷超过 [`MAX_BYTES`]。
    TooLarge(usize),
}

impl std::fmt::Display for PayloadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Truncated => write!(f, "物品内容数据不完整"),
            Self::UnknownVersion(v) => write!(f, "物品内容数据版本 {v} 太新，当前游戏不认识"),
            Self::Invalid(why) => write!(f, "物品内容数据无法使用：{why}"),
            Self::TooLarge(n) => write!(f, "物品内容数据 {n} 字节，超过上限 {MAX_BYTES}"),
        }
    }
}

impl std::error::Error for PayloadError {}

/// 物品运行期编号与稳定键名互转。由物品表实现，方块实体只用不实现。
pub trait ItemKeys {
    /// 编号对应的键名，如 `iron_ingot`；编号无效返回 `None`。
    fn key_of(&self, item: u32) -> Option<String>;
    /// 键名对应的编号；这份物品表里没有这个键（例如相关模组没装）返回 `None`。
    fn id_of(&self, key: &str) -> Option<u32>;
}

/// 一份带域名和版本号的内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Payload {
    /// 域名，如 `chest`、`machine`、`tank`。同一件物品上每个域最多一份。
    pub domain: String,
    /// 编码版本，由域自己维护。
    pub version: u8,
    /// 内容字节，不超过 [`MAX_BYTES`]。
    pub bytes: Vec<u8>,
}

/// 方块实体的内容导出与导入。箱子由物流线程实现，机器由工业线程实现，
/// 想让别的方块实体也能被中键带走的，照这个接口实现即可。
///
/// 约定：
/// - 导出是只读的，不改方块实体。内容是空的返回 `None`，物品就不带数据，仍能和普通物品堆叠。
/// - 导入前方块实体是刚放下的初始状态。导入失败时方块实体保持初始状态，不能留下一半。
/// - 遇到比 [`BlockEntityPayload::version`] 新的版本返回 [`PayloadError::UnknownVersion`]。
/// - 物品一律用 [`ItemKeys`] 转成键名写入；导入时认不出的键跳过那一项，不让整份失败。
pub trait BlockEntityPayload {
    /// 域名，同一种方块实体永远不变。
    fn domain(&self) -> &'static str;
    /// 当前编码版本。
    fn version(&self) -> u8;
    /// 导出内容；没有内容可带返回 `None`。
    fn export(&self, keys: &dyn ItemKeys) -> Option<Vec<u8>>;
    /// 按 `version` 解读 `bytes` 并还原内容。
    fn import(
        &mut self,
        version: u8,
        bytes: &[u8],
        keys: &dyn ItemKeys,
    ) -> Result<(), PayloadError>;
}

/// 取出一个方块实体的载荷，附上域名和版本。超过 [`MAX_BYTES`] 报错。
pub fn export_payload(
    entity: &dyn BlockEntityPayload,
    keys: &dyn ItemKeys,
) -> Result<Option<Payload>, PayloadError> {
    let Some(bytes) = entity.export(keys) else {
        return Ok(None);
    };
    if bytes.len() > MAX_BYTES {
        return Err(PayloadError::TooLarge(bytes.len()));
    }
    Ok(Some(Payload {
        domain: entity.domain().to_string(),
        version: entity.version(),
        bytes,
    }))
}

/// 把载荷还原进方块实体。域名对不上算 [`PayloadError::Invalid`]；版本比当前新算
/// [`PayloadError::UnknownVersion`]。
pub fn import_payload(
    entity: &mut dyn BlockEntityPayload,
    payload: &Payload,
    keys: &dyn ItemKeys,
) -> Result<(), PayloadError> {
    if payload.domain != entity.domain() {
        return Err(PayloadError::Invalid(format!(
            "域 {} 不能放进 {}",
            payload.domain,
            entity.domain()
        )));
    }
    if payload.version > entity.version() {
        return Err(PayloadError::UnknownVersion(payload.version));
    }
    entity.import(payload.version, &payload.bytes, keys)
}
