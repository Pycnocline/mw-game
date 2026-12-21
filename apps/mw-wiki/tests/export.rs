use mw_wiki::{default_export, to_script, FORMAT};

#[test]
fn export_covers_items_and_recipes() {
    let v = default_export().unwrap();
    assert_eq!(v["format"], FORMAT);
    let items = v["items"].as_array().unwrap();
    let recipes = v["recipes"].as_array().unwrap();
    assert!(items.len() > 100 && recipes.len() > 100);
    // 每条配方引用的物品都在物品表里。
    let keys: std::collections::HashSet<&str> =
        items.iter().map(|i| i["key"].as_str().unwrap()).collect();
    for r in recipes {
        assert!(keys.contains(r["output"]["item"].as_str().unwrap()));
        for i in r["inputs"].as_array().into_iter().flatten() {
            assert!(keys.contains(i["item"].as_str().unwrap()));
        }
        for c in r["cells"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| c.as_str())
        {
            assert!(keys.contains(c));
        }
    }
}

#[test]
fn script_is_loadable_by_page() {
    let s = to_script(&default_export().unwrap());
    assert!(s.starts_with("window.MW_WIKI = {") && s.ends_with(";\n"));
}

#[test]
fn site_writes_all_files() {
    let dir = std::env::temp_dir().join(format!("mw-wiki-test-{}", std::process::id()));
    mw_wiki::write_site(&dir, &default_export().unwrap()).unwrap();
    for f in ["data.js", "index.html", "wiki.css", "wiki.js"] {
        assert!(dir.join(f).metadata().unwrap().len() > 0, "{f}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
