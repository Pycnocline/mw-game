//! 材质包里的机器造型：哪个方块用哪份造型，以及造型的编号。

use super::{crowd::Crowd, Rig, Slots};
use crate::voxel::models::Models;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

/// 一个材质包的全部机器造型。造型编号按名字排，和 [`Crowd::find`] 给的一致。
#[derive(Clone, Debug, Default)]
pub struct RigBook {
    rigs: BTreeMap<String, Rig>,
    /// 方块名到造型名。
    blocks: BTreeMap<String, String>,
}

impl RigBook {
    /// 有造型的方块：方块名、造型编号、造型。
    pub fn blocks(&self) -> impl Iterator<Item = (&str, u32, &Rig)> {
        self.blocks.iter().filter_map(|(block, name)| {
            let at = self.rigs.keys().position(|n| n == name)?;
            Some((block.as_str(), at as u32, self.rigs.get(name)?))
        })
    }

    /// 名叫 `name` 的造型和它的编号，不管有没有方块用它。
    pub fn find(&self, name: &str) -> Option<(u32, &Rig)> {
        let at = self.rigs.keys().position(|n| n == name)?;
        Some((at as u32, self.rigs.get(name)?))
    }

    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    /// 连机身带部件的形状库。
    pub fn crowd(&self, slots: &Slots) -> Crowd {
        Crowd::whole(&self.rigs, slots)
    }
}

/// 材质包目录下 `models/rigs/` 里每个主题的造型文件，按文件名排。没有这个目录就是空的。
pub fn topics(pack: &Path) -> Result<Vec<String>, String> {
    let folder = pack.join("models/rigs");
    let Ok(entries) = std::fs::read_dir(&folder) else {
        return Ok(Vec::new());
    };
    let mut files: Vec<_> = entries
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    let read = |path| std::fs::read_to_string(path).map_err(|e| format!("{path:?}：{e}"));
    files.iter().map(read).collect()
}

impl Models {
    /// 读方块表里的 `rig` 字段和各主题的造型（见 [`topics`]）。造型用到的贴图和模型贴图一样编号。
    pub fn add_rigs(
        &mut self,
        blocks_json: &str,
        topics: &[impl AsRef<str>],
    ) -> Result<(), String> {
        let root: Value =
            serde_json::from_str(blocks_json).map_err(|e| format!("blocks.json：{e}"))?;
        let mut rigs = BTreeMap::new();
        for topic in topics {
            for (name, rig) in super::parse(topic.as_ref())? {
                if rigs.contains_key(&name) {
                    return Err(format!("两个主题都有造型 {name}"));
                }
                rigs.insert(name, rig);
            }
        }
        let table = root.get("blocks").and_then(Value::as_object);
        let mut blocks = BTreeMap::new();
        for (block, entry) in table.into_iter().flatten() {
            let Some(name) = entry.get("rig").and_then(Value::as_str) else {
                continue;
            };
            if !rigs.contains_key(name) {
                return Err(format!("{block}：没有造型 {name}"));
            }
            blocks.insert(block.clone(), name.to_owned());
        }
        for name in super::textures(&rigs) {
            self.intern(&name);
        }
        self.rigs = RigBook { rigs, blocks };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RIGS: &str = r#"{"b":{"size":[1,1,1],"groups":[{"solids":[
        {"box":[0,0,0,16,4,16],"tex":{"all":"rig_x"}}]}]},
        "a":{"size":[1,2,1],"groups":[]}}"#;

    #[test]
    fn blocks_find_their_rig_and_its_tiles_get_ids() {
        let mut models = Models::default();
        let blocks = r#"{"blocks":{"base:m":{"rig":"b"},"base:n":{}}}"#;
        models.add_rigs(blocks, &[RIGS]).unwrap();
        let found: Vec<_> = models
            .rigs
            .blocks()
            .map(|(b, i, r)| (b, i, r.size))
            .collect();
        assert_eq!(found, [("base:m", 1, [1, 1, 1])]);
        assert!(models.textures().any(|(_, n)| n == "rig_x"));
        let crowd = models.rigs.crowd(&Slots::default());
        assert_eq!(crowd.find("b"), Some(1));
    }

    #[test]
    fn an_unknown_rig_is_an_error_naming_the_block() {
        let blocks = r#"{"blocks":{"base:m":{"rig":"zzz"}}}"#;
        let error = Models::default().add_rigs(blocks, &[RIGS]).unwrap_err();
        assert!(error.contains("base:m") && error.contains("zzz"));
    }

    #[test]
    fn topics_add_up_and_may_not_share_a_name() {
        let other = r#"{"c":{"size":[1,1,1],"groups":[]}}"#;
        let blocks = r#"{"blocks":{"base:m":{"rig":"b"},"base:n":{"rig":"c"}}}"#;
        let mut models = Models::default();
        models.add_rigs(blocks, &[RIGS, other]).unwrap();
        assert_eq!(models.rigs.blocks().count(), 2);
        assert!(models.add_rigs(blocks, &[RIGS, other, other]).is_err());
    }
}
