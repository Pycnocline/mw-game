//! 服务端指令里的物品名和方块名：`base:` 可省、不分大小写，写错时回最接近的标准名。

use anyhow::{bail, Result};
use mw_core::names::{bare_name, closest, standard_name, Named};
use mw_items::ItemRegistry;

/// `word` 指的物品在物品表里的键。
pub(super) fn item_key(registry: &ItemRegistry, word: &str) -> Result<String> {
    let bare = bare_name(word);
    if let Some(key) = [bare.clone(), standard_name(word)]
        .into_iter()
        .find(|k| registry.id(k).is_some())
    {
        return Ok(key);
    }
    let known = registry.ids().map(|i| Named::new(&registry.get(i).key, ""));
    unknown("item", word, &known.collect::<Vec<_>>())
}

/// `word` 指的方块的标准名。
pub(super) fn block_name(known: &[String], word: &str) -> Result<String> {
    let name = standard_name(word);
    if known.contains(&name) {
        return Ok(name);
    }
    let known: Vec<_> = known.iter().map(|n| Named::new(n, "")).collect();
    unknown("block", word, &known)
}

fn unknown(what: &str, word: &str, known: &[Named]) -> Result<String> {
    let near: Vec<&str> = closest(known, word, 5)
        .iter()
        .map(|n| n.id.as_str())
        .collect();
    if near.is_empty() {
        bail!("unknown {what} {word}");
    }
    bail!("unknown {what} {word}, did you mean {}", near.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_accept_short_and_mixed_case_names_and_suggest_on_typos() {
        let known = vec!["base:stone".to_owned(), "base:tnt".to_owned()];
        for word in ["tnt", "base:TNT", "Base:Tnt"] {
            assert_eq!(block_name(&known, word).unwrap(), "base:tnt", "{word}");
        }
        let err = block_name(&known, "stnoe").unwrap_err().to_string();
        assert_eq!(err, "unknown block stnoe, did you mean base:stone");
        let err = block_name(&known, "zzzzzz").unwrap_err().to_string();
        assert_eq!(err, "unknown block zzzzzz");
    }

    #[test]
    fn items_resolve_to_the_table_key() {
        let (items, _) = mw_sandbox::builtin().unwrap();
        for word in ["tnt", "base:TNT"] {
            assert_eq!(item_key(&items, word).unwrap(), "tnt", "{word}");
        }
        let err = item_key(&items, "base:tnnt").unwrap_err().to_string();
        assert!(err.contains("did you mean base:tnt"), "{err}");
    }
}
