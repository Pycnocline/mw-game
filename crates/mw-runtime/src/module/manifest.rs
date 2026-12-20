//! 编译期玩法包清单、确定性依赖解析与存档兼容性校验。底座只执行通用规则，不认识具体玩法。

use mw_save::{Reader, Writer};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// 语义化版本号（主版本.次版本.修订号）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SemVer {
    /// 不兼容接口变更时递增。
    pub major: u32,
    /// 向后兼容地新增能力时递增。
    pub minor: u32,
    /// 向后兼容地修复缺陷时递增。
    pub patch: u32,
}

impl SemVer {
    /// 构造语义化版本号。
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }
    /// 满足最低兼容要求：主版本相同，且次版本与修订号不低于 `min`。
    pub const fn satisfies(self, min: SemVer) -> bool {
        self.major == min.major
            && (self.minor > min.minor || (self.minor == min.minor && self.patch >= min.patch))
    }
}

impl fmt::Display for SemVer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// 玩法包对另一玩法包的最低兼容版本依赖。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PackDep {
    /// 被依赖玩法包的稳定标识。
    pub id: &'static str,
    /// 可接受的最低版本。
    pub min_version: SemVer,
}

/// 编译期玩法包静态清单。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PackManifest {
    /// 玩法包唯一标识（非空 ASCII `[a-z][a-z0-9_]*`）。
    pub id: &'static str,
    /// 玩法包当前版本。
    pub version: SemVer,
    /// 要求的最低兼容底座版本。
    pub engine_min: SemVer,
    /// 前置依赖清单。
    pub deps: &'static [PackDep],
    /// 与本包互斥、不得同时启用的玩法包标识。
    pub conflicts: &'static [&'static str],
    /// 本包独占的内容命名空间。
    pub namespaces: &'static [&'static str],
    /// 本包独占的系统存档域。
    pub domains: &'static [&'static str],
}

/// 玩法包解析或存档兼容性校验失败的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackError {
    /// 标识、依赖、互斥、命名空间或存档域不合法（所属包，非法值）。
    InvalidId(String, String),
    /// 存在重复的玩法包标识。
    DuplicatePack(String),
    /// 命名空间被多个玩法包声明（命名空间，先声明包，后声明包）。
    NamespaceConflict(String, String, String),
    /// 存档域被多个玩法包声明（存档域，先声明包，后声明包）。
    DomainConflict(String, String, String),
    /// 底座版本不兼容（包，要求最低版本，实际版本）。
    IncompatibleEngine(String, SemVer, SemVer),
    /// 缺少必需的前置依赖（包，依赖标识）。
    MissingDependency(String, String),
    /// 依赖版本不满足要求（包，依赖，要求最低版本，实际版本）。
    IncompatibleDependency(String, String, SemVer, SemVer),
    /// 两个玩法包互斥（字典序较小包，较大包）。
    MutuallyExclusive(String, String),
    /// 存在循环依赖（受阻的包标识升序列表）。
    Cycle(Vec<String>),
    /// 存档中记录的玩法包版本高于当前已装配版本（包，存档版本，当前版本）。
    SavedPackTooNew(String, SemVer, SemVer),
    /// 拒绝缺失策略下缺少存档已记录的玩法包（包，存档版本）。
    MissingRequiredPack(String, SemVer),
}

/// 存档中记录的玩法包在当前装配中缺失时的处理策略。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissingPackPolicy {
    /// 保留缺失包的存档域、名称表和版本记录，待重装后恢复。
    KeepDormant,
    /// 拒绝加载缺少原玩法包的存档。
    Refuse,
}

/// 校验通过且已完成确定性拓扑排序的玩法包装配计划。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackPlan {
    /// 按依赖先后排列的玩法包清单；同层节点按 `id` 升序排列。
    pub ordered: Vec<PackManifest>,
}

impl PackPlan {
    /// 是否包含指定玩法包。
    pub fn contains(&self, id: &str) -> bool {
        self.get(id).is_some()
    }
    /// 按标识查询清单。
    pub fn get(&self, id: &str) -> Option<&PackManifest> {
        self.ordered.iter().find(|p| p.id == id)
    }
    /// 已解析的玩法包数量。
    pub fn len(&self) -> usize {
        self.ordered.len()
    }
    /// 是否没有任何玩法包。
    pub fn is_empty(&self) -> bool {
        self.ordered.is_empty()
    }
}

/// 存档中记录的玩法包及版本（含当前未启用而休眠的包）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SavedPacks {
    pub(super) packs: BTreeMap<String, SemVer>,
}

impl SavedPacks {
    /// 从当前装配计划生成已装玩法包记录。
    pub fn from_plan(plan: &PackPlan) -> Self {
        Self::default().merge_with_plan(plan)
    }
    /// 与新装配计划合并：更新活跃包版本，保留未装配休眠包的版本记录。
    pub fn merge_with_plan(&self, plan: &PackPlan) -> Self {
        let mut packs = self.packs.clone();
        for p in &plan.ordered {
            packs.insert(p.id.into(), p.version);
        }
        Self { packs }
    }
    /// 核对存档记录与当前装配计划；`KeepDormant` 下返回升序休眠包列表。
    pub fn verify_against(
        &self,
        plan: &PackPlan,
        policy: MissingPackPolicy,
    ) -> Result<Vec<String>, PackError> {
        let mut dormant = Vec::new();
        for (id, &s) in &self.packs {
            if let Some(i) = plan.get(id) {
                if s > i.version {
                    return Err(PackError::SavedPackTooNew(id.clone(), s, i.version));
                }
            } else if policy == MissingPackPolicy::KeepDormant {
                dormant.push(id.clone());
            } else {
                return Err(PackError::MissingRequiredPack(id.clone(), s));
            }
        }
        Ok(dormant)
    }
    /// 编码为小端字节序列，供运行时元数据写入。
    pub fn encode(&self, w: &mut Writer) {
        w.u32(self.packs.len() as u32);
        for (id, v) in &self.packs {
            w.str(id).u32(v.major).u32(v.minor).u32(v.patch);
        }
    }
    /// 从字节序列解码；仅消费本段数据，非法标识或重复条目返回错误。
    pub fn decode(r: &mut Reader<'_>) -> Result<Self, String> {
        let (count, mut packs) = (r.u32()? as usize, BTreeMap::new());
        for _ in 0..count {
            let id = r.str()?;
            if !valid_id(id, false) {
                return Err(format!("存档中的玩法包标识无效：{id}"));
            }
            let ver = SemVer::new(r.u32()?, r.u32()?, r.u32()?);
            if packs.insert(id.into(), ver).is_some() {
                return Err(format!("存档中的玩法包记录重复：{id}"));
            }
        }
        Ok(Self { packs })
    }
    /// 查询指定玩法包在存档中的版本。
    pub fn version_of(&self, id: &str) -> Option<SemVer> {
        self.packs.get(id).copied()
    }
    /// 记录的玩法包总数（含休眠包）。
    pub fn len(&self) -> usize {
        self.packs.len()
    }
    /// 是否没有任何记录。
    pub fn is_empty(&self) -> bool {
        self.packs.is_empty()
    }
}

pub(super) fn valid_id(s: &str, dash: bool) -> bool {
    let b = s.as_bytes();
    b.first().is_some_and(u8::is_ascii_lowercase)
        && b[1..].iter().all(|&c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || (dash && c == b'-')
        })
}

fn valid_dom(s: &str) -> bool {
    s.split_once(':').map_or_else(
        || valid_id(s, true),
        |(a, b)| valid_id(a, true) && valid_id(b, true),
    )
}

/// 校验全部玩法包清单并生成确定性拓扑加载顺序（与输入顺序无关）。
pub fn resolve_packs(eng: SemVer, manifests: &[PackManifest]) -> Result<PackPlan, PackError> {
    use PackError as E;
    let mut by_id = BTreeMap::new();
    for m in manifests {
        if !valid_id(m.id, false) {
            return Err(E::InvalidId(m.id.into(), m.id.into()));
        }
        if by_id.insert(m.id, m).is_some() {
            return Err(E::DuplicatePack(m.id.into()));
        }
    }
    let (mut ns, mut dom) = (BTreeMap::new(), BTreeMap::new());
    for &m in by_id.values() {
        let id = m.id;
        if !eng.satisfies(m.engine_min) {
            return Err(E::IncompatibleEngine(id.into(), m.engine_min, eng));
        }
        for &k in m.namespaces {
            if !valid_id(k, false) {
                return Err(E::InvalidId(id.into(), k.into()));
            }
            if let Some(p) = ns.insert(k, id).filter(|&x| x != id) {
                return Err(E::NamespaceConflict(k.into(), p.into(), id.into()));
            }
        }
        for &k in m.domains {
            if !valid_dom(k) {
                return Err(E::InvalidId(id.into(), k.into()));
            }
            if let Some(p) = dom.insert(k, id).filter(|&x| x != id) {
                return Err(E::DomainConflict(k.into(), p.into(), id.into()));
            }
        }
        for &o in m.conflicts {
            if !valid_id(o, false) {
                return Err(E::InvalidId(id.into(), o.into()));
            }
            if by_id.contains_key(o) {
                let (a, b) = if id <= o { (id, o) } else { (o, id) };
                return Err(E::MutuallyExclusive(a.into(), b.into()));
            }
        }
        for d in m.deps {
            if !valid_id(d.id, false) {
                return Err(E::InvalidId(id.into(), d.id.into()));
            }
            let Some(&t) = by_id.get(d.id) else {
                return Err(E::MissingDependency(id.into(), d.id.into()));
            };
            if !t.version.satisfies(d.min_version) {
                return Err(E::IncompatibleDependency(
                    id.into(),
                    d.id.into(),
                    d.min_version,
                    t.version,
                ));
            }
        }
    }
    let (mut ordered, mut done) = (Vec::with_capacity(by_id.len()), BTreeSet::new());
    while ordered.len() < by_id.len() {
        let Some(&m) = by_id
            .values()
            .find(|m| !done.contains(m.id) && m.deps.iter().all(|d| done.contains(d.id)))
        else {
            let stuck = by_id.keys().filter(|&&k| !done.contains(k));
            return Err(E::Cycle(stuck.map(|&k| k.into()).collect()));
        };
        done.insert(m.id);
        ordered.push(*m);
    }
    Ok(PackPlan { ordered })
}
