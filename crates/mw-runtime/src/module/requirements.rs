//! 权威必需玩法包清单、确定性摘要、联机核对错误与 `SavedPacks` 文本编解码。

use super::manifest::{valid_id, PackPlan, SemVer};
use super::mismatch::RequirementMismatch;
use super::sha256::sha256;
use mw_save::{Reader, Writer};
use std::collections::{BTreeMap, BTreeSet};

/// 当前底座语义化版本，与工作区包版本保持一致。
pub const ENGINE_VERSION: SemVer = SemVer::new(0, 2, 0);

/// 必需玩法包清单规范编码的版本号。
pub const PACK_REQUIREMENTS_VERSION: u32 = 1;

/// 单个必需玩法包的稳定标识与精确版本。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequiredPack {
    /// 玩法包唯一标识（非空 ASCII `[a-z][a-z0-9_]*`）。
    pub id: String,
    /// 必需的语义化版本。
    pub version: SemVer,
}

impl RequiredPack {
    /// 构造一条必需玩法包记录。
    pub fn new(id: impl Into<String>, version: SemVer) -> Self {
        Self {
            id: id.into(),
            version,
        }
    }
}

/// 从生效 [`PackPlan`] 导出的权威必需玩法包清单及确定性 SHA-256 摘要。
///
/// 不包含休眠包与纯外观本地资源包；空包列表仍绑定底座版本与摘要。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackRequirements {
    /// 权威底座版本。
    pub engine_version: SemVer,
    /// 按确定性加载顺序排列的必需玩法包列表。
    pub required: Vec<RequiredPack>,
    /// 覆盖编码版本、底座版本与有序 `(id, version)` 列表的 SHA-256 摘要。
    pub digest: [u8; 32],
}

impl PackRequirements {
    /// 从生效装配计划构造权威必需清单并计算确定性摘要。
    pub fn from_plan(engine_version: SemVer, plan: &PackPlan) -> Self {
        let required: Vec<RequiredPack> = plan
            .ordered
            .iter()
            .map(|p| RequiredPack::new(p.id, p.version))
            .collect();
        let digest = Self::compute_digest(engine_version, &required);
        Self {
            engine_version,
            required,
            digest,
        }
    }

    /// 构造仅包含底座版本的空玩法包清单。
    pub fn empty(engine_version: SemVer) -> Self {
        let digest = Self::compute_digest(engine_version, &[]);
        Self {
            engine_version,
            required: Vec::new(),
            digest,
        }
    }

    /// 从显式有序清单构造必需清单并计算摘要（供测试与核对工具使用）。
    pub fn from_entries(engine_version: SemVer, required: Vec<RequiredPack>) -> Self {
        let digest = Self::compute_digest(engine_version, &required);
        Self {
            engine_version,
            required,
            digest,
        }
    }

    /// 计算规范编码对应的 SHA-256 摘要。
    pub fn compute_digest(engine_version: SemVer, required: &[RequiredPack]) -> [u8; 32] {
        sha256(&encode_canonical_body(engine_version, required))
    }

    /// 返回参与摘要计算的规范字节序列。
    pub fn canonical_bytes(&self) -> Vec<u8> {
        encode_canonical_body(self.engine_version, &self.required)
    }

    /// 检查 `self.digest` 是否与当前字段内容一致。
    pub fn verify_digest(&self) -> bool {
        self.digest == Self::compute_digest(self.engine_version, &self.required)
    }

    /// 返回按加载顺序排列的玩法包标识。
    pub fn ordered_ids(&self) -> Vec<&str> {
        self.required.iter().map(|p| p.id.as_str()).collect()
    }

    /// 校验客户端清单与服务端权威清单是否完全一致。
    pub fn verify_client(&self, local: &Self) -> Result<(), RequirementMismatch> {
        if self.engine_version != local.engine_version {
            return Err(RequirementMismatch::EngineVersion {
                expected: self.engine_version,
                actual: local.engine_version,
            });
        }
        let local_map: BTreeMap<&str, SemVer> = local
            .required
            .iter()
            .map(|p| (p.id.as_str(), p.version))
            .collect();
        let server_map: BTreeMap<&str, SemVer> = self
            .required
            .iter()
            .map(|p| (p.id.as_str(), p.version))
            .collect();
        for (id, &expected) in &server_map {
            match local_map.get(id) {
                None => {
                    return Err(RequirementMismatch::MissingPack {
                        id: (*id).to_owned(),
                        expected,
                    });
                }
                Some(&actual) if actual != expected => {
                    return Err(RequirementMismatch::VersionMismatch {
                        id: (*id).to_owned(),
                        expected,
                        actual,
                    });
                }
                Some(_) => {}
            }
        }
        for (id, &actual) in &local_map {
            if !server_map.contains_key(id) {
                return Err(RequirementMismatch::UnexpectedPack {
                    id: (*id).to_owned(),
                    actual,
                });
            }
        }
        let expected_order: Vec<String> = self.required.iter().map(|p| p.id.clone()).collect();
        let actual_order: Vec<String> = local.required.iter().map(|p| p.id.clone()).collect();
        if expected_order != actual_order {
            return Err(RequirementMismatch::OrderMismatch {
                expected: expected_order,
                actual: actual_order,
            });
        }
        if !self.verify_digest() || !local.verify_digest() || self.digest != local.digest {
            return Err(RequirementMismatch::DigestMismatch {
                expected: self.digest,
                actual: local.digest,
            });
        }
        Ok(())
    }

    /// 编码为规范小端字节序列（含摘要），供网络握手帧传输。
    pub fn encode(&self, w: &mut Writer) {
        write_canonical_body(w, self.engine_version, &self.required);
        for b in self.digest {
            w.u8(b);
        }
    }

    /// 编码为独立字节向量。
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = Writer::new();
        self.encode(&mut w);
        w.finish()
    }

    /// 从字节序列解码并核对版本、标识合法性、唯一性与摘要。
    pub fn decode(r: &mut Reader<'_>) -> Result<Self, String> {
        let version = r.u32()?;
        if version != PACK_REQUIREMENTS_VERSION {
            return Err(format!("不支持的必需包清单版本：{version}"));
        }
        let engine_version = SemVer::new(r.u32()?, r.u32()?, r.u32()?);
        let count = r.u32()? as usize;
        if count > 256 {
            return Err(format!("必需玩法包数量超出上限：{count}"));
        }
        let mut seen = BTreeSet::new();
        let mut required = Vec::with_capacity(count);
        for _ in 0..count {
            let id = r.str()?;
            if !valid_id(id, false) {
                return Err(format!("必需玩法包标识无效：{id}"));
            }
            if !seen.insert(id.to_owned()) {
                return Err(format!("必需玩法包重复：{id}"));
            }
            let ver = SemVer::new(r.u32()?, r.u32()?, r.u32()?);
            required.push(RequiredPack::new(id, ver));
        }
        let mut digest = [0u8; 32];
        for slot in &mut digest {
            *slot = r.u8()?;
        }
        let req = Self {
            engine_version,
            required,
            digest,
        };
        if !req.verify_digest() {
            return Err("必需玩法包清单摘要校验失败".into());
        }
        Ok(req)
    }

    /// 从完整字节切片解码并拒绝尾部多余字节。
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        let req = Self::decode(&mut r)?;
        if !r.is_empty() {
            return Err("必需玩法包清单含有尾部多余字节".into());
        }
        Ok(req)
    }
}

fn write_canonical_body(w: &mut Writer, engine_version: SemVer, required: &[RequiredPack]) {
    w.u32(PACK_REQUIREMENTS_VERSION)
        .u32(engine_version.major)
        .u32(engine_version.minor)
        .u32(engine_version.patch)
        .u32(required.len() as u32);
    for pack in required {
        w.str(&pack.id)
            .u32(pack.version.major)
            .u32(pack.version.minor)
            .u32(pack.version.patch);
    }
}

fn encode_canonical_body(engine_version: SemVer, required: &[RequiredPack]) -> Vec<u8> {
    let mut w = Writer::new();
    write_canonical_body(&mut w, engine_version, required);
    w.finish()
}
