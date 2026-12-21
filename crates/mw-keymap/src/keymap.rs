//! 动作登记表加玩家的改键。

use crate::Scene;
use std::collections::BTreeMap;

/// 一个可以绑键的动作。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionDef {
    /// `命名空间:名称`，改键按它保存。
    pub id: String,
    /// 显示名称：本地化键名，或现成的文字。
    pub name: String,
    /// 适用场景。
    pub scene: Scene,
    /// 建议按键；空串表示默认不绑。
    pub suggested: String,
}

/// 登记失败的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegisterError {
    /// id 不是 `命名空间:名称`。
    BadId(String),
    /// id 已经登记过。
    Duplicate(String),
}

#[derive(Clone, Debug, PartialEq)]
struct Entry {
    def: ActionDef,
    builtin: bool,
}

/// 动作登记表与当前键位。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Keymap {
    entries: Vec<Entry>,
    /// 玩家改过的键；空串表示玩家主动解绑。没登记的 id 原样保留，扩展装回来还在。
    overrides: BTreeMap<String, String>,
}

impl Keymap {
    fn add(&mut self, def: ActionDef, builtin: bool) -> Result<(), RegisterError> {
        match def.id.split_once(':') {
            Some((ns, name)) if !ns.is_empty() && !name.is_empty() => {}
            _ => return Err(RegisterError::BadId(def.id)),
        }
        if self.action(&def.id).is_some() {
            return Err(RegisterError::Duplicate(def.id));
        }
        self.entries.push(Entry { def, builtin });
        Ok(())
    }

    /// 底座登记自带动作：建议键即默认键。
    pub fn add_builtin(&mut self, def: ActionDef) -> Result<(), RegisterError> {
        self.add(def, true)
    }

    /// 扩展登记动作：建议键已被占用时默认不绑。
    pub fn register(&mut self, def: ActionDef) -> Result<(), RegisterError> {
        self.add(def, false)
    }

    /// 按登记顺序列出动作。
    pub fn actions(&self) -> impl Iterator<Item = &ActionDef> {
        self.entries.iter().map(|e| &e.def)
    }

    /// 按 id 找动作。
    pub fn action(&self, id: &str) -> Option<&ActionDef> {
        self.actions().find(|a| a.id == id)
    }

    /// 动作当前的键；没绑返回空串。
    pub fn binding(&self, id: &str) -> &str {
        if let Some(k) = self.overrides.get(id) {
            return k;
        }
        match self.entries.iter().find(|e| e.def.id == id) {
            Some(e) if e.builtin || self.suggestion_free(e) => &e.def.suggested,
            _ => "",
        }
    }

    /// 扩展的建议键是否没人用：自带动作的默认键、玩家改过的键、更早登记的扩展都优先。
    fn suggestion_free(&self, me: &Entry) -> bool {
        let want = me.def.suggested.as_str();
        let mut earlier = true;
        for other in &self.entries {
            if other.def.id == me.def.id {
                earlier = false;
                continue;
            }
            if !other.def.scene.clashes(&me.def.scene) {
                continue;
            }
            let held = match self.overrides.get(&other.def.id) {
                Some(k) => k == want,
                None => {
                    other.def.suggested == want
                        && (other.builtin || (earlier && self.suggestion_free(other)))
                }
            };
            if held {
                return false;
            }
        }
        true
    }

    /// 把键绑给动作。允许撞键，撞了由 [`Self::conflicts`] 报出来。
    pub fn bind(&mut self, id: &str, chord: &str) {
        self.overrides.insert(id.to_string(), chord.to_string());
    }

    /// 解绑。
    pub fn unbind(&mut self, id: &str) {
        self.bind(id, "");
    }

    /// 单个动作恢复默认。
    pub fn reset(&mut self, id: &str) {
        self.overrides.remove(id);
    }

    /// 全部恢复默认。
    pub fn reset_all(&mut self) {
        self.overrides.clear();
    }

    /// 玩家改过的键，用于存盘和导出方案。
    pub fn overrides(&self) -> &BTreeMap<String, String> {
        &self.overrides
    }

    /// 整体换上一套改键（读设置、导入方案）。
    pub fn set_overrides(&mut self, overrides: BTreeMap<String, String>) {
        self.overrides = overrides;
    }

    /// 绑在这个键上的所有动作。
    pub fn on_chord<'a>(&'a self, chord: &'a str) -> impl Iterator<Item = &'a ActionDef> + 'a {
        self.actions()
            .filter(move |a| !chord.is_empty() && self.binding(&a.id) == chord)
    }

    /// 按场景优先级找动作：`scenes` 靠前的层先认，同层先登记的先认。
    pub fn lookup(&self, chord: &str, scenes: &[Scene]) -> Option<&ActionDef> {
        for scene in scenes {
            let hit = self
                .actions()
                .find(|a| a.scene == *scene && !chord.is_empty() && self.binding(&a.id) == chord);
            if hit.is_some() {
                return hit;
            }
        }
        None
    }

    /// 与这个动作抢同一个键的其他动作。
    pub fn conflicts(&self, id: &str) -> Vec<&ActionDef> {
        let Some(me) = self.action(id) else {
            return Vec::new();
        };
        let key = self.binding(id);
        self.actions()
            .filter(|a| a.id != id && !key.is_empty() && self.binding(&a.id) == key)
            .filter(|a| a.scene.clashes(&me.scene))
            .collect()
    }
}
