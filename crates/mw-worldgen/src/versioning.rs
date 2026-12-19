//! 世界生成器版本钉选记录与多版本目录。
//!
//! 存档元数据通过 [`RECORD_GENERATOR_VERSION`] 与 [`RECORD_GENERATOR_PRESET`]
//! 记录创建该世界时使用的生成器版本与预设。缺失记录的旧档默认视为
//! `v1 / standard`，加载时由 [`GeneratorCatalog`] 按钉选版本创建生成器，
//! 避免算法迭代后新旧区块出现接缝。

use crate::hash::GENERATOR_VERSION;
use std::collections::BTreeMap;

/// 元数据记录键：世界生成器版本（正整数）。
pub const RECORD_GENERATOR_VERSION: &str = "generator.version";

/// 元数据记录键：世界生成器预设名称。
pub const RECORD_GENERATOR_PRESET: &str = "generator.preset";

/// 未显式指定预设时的默认名称。
pub const DEFAULT_PRESET: &str = "standard";

/// 存档钉选的生成器版本与预设。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratorPin {
    /// 生成器版本号，必须大于 0。
    pub version: u32,
    /// 生成器预设名称，不得为空或仅含空白。
    pub preset: String,
}

impl Default for GeneratorPin {
    fn default() -> Self {
        Self {
            version: GENERATOR_VERSION,
            preset: DEFAULT_PRESET.to_owned(),
        }
    }
}

impl GeneratorPin {
    /// 构造并校验生成器钉选信息。
    pub fn new(version: u32, preset: impl Into<String>) -> Result<Self, String> {
        if version == 0 {
            return Err("生成器版本必须大于 0".into());
        }
        let preset = preset.into();
        if preset.trim().is_empty() {
            return Err("生成器预设名称不能为空".into());
        }
        Ok(Self { version, preset })
    }
}

/// 从元数据记录表中读取生成器钉选信息。
///
/// 缺失的键默认回退为当前基础版本（v1）与 `standard` 预设；
/// 显式存在但值为 `0`、非数字或空白预设时返回错误。
pub fn read_pin(records: &BTreeMap<String, String>) -> Result<GeneratorPin, String> {
    let version = match records.get(RECORD_GENERATOR_VERSION) {
        Some(raw) => {
            let parsed = raw
                .parse::<u32>()
                .map_err(|_| format!("无效的生成器版本记录: {raw}"))?;
            if parsed == 0 {
                return Err("生成器版本必须大于 0".into());
            }
            parsed
        }
        None => GENERATOR_VERSION,
    };
    let preset = match records.get(RECORD_GENERATOR_PRESET) {
        Some(raw) => {
            if raw.trim().is_empty() {
                return Err("生成器预设名称不能为空".into());
            }
            raw.clone()
        }
        None => DEFAULT_PRESET.to_owned(),
    };
    Ok(GeneratorPin { version, preset })
}

/// 将生成器钉选信息写入元数据记录表。
pub fn write_pin(records: &mut BTreeMap<String, String>, pin: &GeneratorPin) {
    records.insert(RECORD_GENERATOR_VERSION.to_owned(), pin.version.to_string());
    records.insert(RECORD_GENERATOR_PRESET.to_owned(), pin.preset.clone());
}

type GeneratorFactory<G> = Box<dyn Fn(i64, &str) -> Result<G, String> + Send + Sync>;

/// 按版本号管理可共存世界生成器的目录。
pub struct GeneratorCatalog<G> {
    factories: BTreeMap<u32, GeneratorFactory<G>>,
}

impl<G> Default for GeneratorCatalog<G> {
    fn default() -> Self {
        Self::new()
    }
}

impl<G> GeneratorCatalog<G> {
    /// 创建空的生成器目录。
    pub fn new() -> Self {
        Self {
            factories: BTreeMap::new(),
        }
    }

    /// 注册指定版本的生成器工厂。
    ///
    /// 版本为 `0` 或已存在时返回错误。工厂接收世界种子与预设名称。
    pub fn register<F>(&mut self, version: u32, factory: F) -> Result<(), String>
    where
        F: Fn(i64, &str) -> Result<G, String> + Send + Sync + 'static,
    {
        if version == 0 {
            return Err("生成器版本必须大于 0".into());
        }
        if self.factories.contains_key(&version) {
            return Err(format!("生成器版本 {version} 已注册"));
        }
        self.factories.insert(version, Box::new(factory));
        Ok(())
    }

    /// 按存档钉选信息与世界种子创建对应版本的生成器实例。
    ///
    /// 若版本未注册、版本为 `0` 或预设为空，返回错误而不会回退到其他版本。
    pub fn create(&self, pin: &GeneratorPin, seed: i64) -> Result<G, String> {
        if pin.version == 0 {
            return Err("生成器版本必须大于 0".into());
        }
        if pin.preset.trim().is_empty() {
            return Err("生成器预设名称不能为空".into());
        }
        let factory = self
            .factories
            .get(&pin.version)
            .ok_or_else(|| format!("不支持的生成器版本: {}", pin.version))?;
        factory(seed, &pin.preset)
    }

    /// 判断目录中是否已注册指定版本。
    pub fn supports(&self, version: u32) -> bool {
        self.factories.contains_key(&version)
    }

    /// 按升序返回所有已注册的生成器版本号。
    pub fn versions(&self) -> Vec<u32> {
        self.factories.keys().copied().collect()
    }

    /// 返回已注册版本数量。
    pub fn len(&self) -> usize {
        self.factories.len()
    }

    /// 判断目录是否为空。
    pub fn is_empty(&self) -> bool {
        self.factories.is_empty()
    }
}
