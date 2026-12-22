//! 宝库谜题方块：状态方块追加在末尾、旧编号不变，且资源包给了外形与亮度。
#![cfg(all(feature = "blocks", feature = "factory"))]

use mw_mod_blocks::puzzles::{state_blocks, WIRES};
use mw_packs::{builtin, BlockStage};
use mw_world::{BlockRegistry, Registry};

fn registry(with_blocks: bool) -> Registry {
    let reg = builtin();
    let manifests: Vec<_> = reg
        .manifests()
        .into_iter()
        .filter(|m| with_blocks || m.id != "blocks")
        .collect();
    let plan = mw_runtime::resolve_packs(mw_runtime::ENGINE_VERSION, &manifests).unwrap();
    let mut out = Registry::new();
    reg.register_blocks_at(&plan, BlockStage::Tail, &mut out)
        .unwrap();
    out
}

#[test]
fn turn_and_lit_blocks_are_appended_and_old_ids_stay() {
    let (before, after) = (registry(false), registry(true));
    for k in WIRES
        .iter()
        .chain(&["vault_lamp", "vault_source", "vault_wire_cross"])
    {
        let name = format!("base:{k}");
        assert_eq!(
            before.lookup(&name),
            after.lookup(&name),
            "{name} 编号不能变"
        );
    }
    // 门类的“开”状态先追加（十个），谜题状态紧随其后，共十个。
    let names = state_blocks();
    let first = after.lookup(&names[0]).unwrap().0;
    for (i, n) in names.iter().enumerate() {
        assert_eq!(
            after.lookup(n).map(|id| id.0),
            Some(first + i as u32),
            "{n}"
        );
    }
    let lit = after.lookup("base:vault_lamp_lit").unwrap();
    assert!(after.def(lit).unwrap().emission > 0);
    let lamp = after.lookup("base:vault_lamp").unwrap();
    assert_eq!(after.def(lamp).unwrap().emission, 0);
    let broken = after.lookup("base:vault_lamp_broken").unwrap();
    assert_eq!(after.def(broken).unwrap().emission, 0, "破损灯不发光");
    let wire = after.lookup("base:vault_wire_tee").unwrap();
    assert!(after.def(wire).unwrap().usable);
    assert!(!after.is_solid(wire), "导线是贴地薄件");
}

#[test]
fn every_puzzle_state_has_parts_in_the_default_pack() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/packs/default/blocks.json"
    );
    let text = std::fs::read_to_string(path).unwrap();
    let mut names = state_blocks();
    names.extend(WIRES.iter().map(|k| format!("base:{k}")));
    for n in names {
        let head = format!("\"{n}\": {{");
        let at = text.find(&head).unwrap_or_else(|| panic!("资源包缺少 {n}"));
        let rest = &text[at + head.len()..];
        let end = rest.find("\n    \"base:").unwrap_or(rest.len());
        assert!(rest[..end].contains("\"parts\""), "{n} 没有 parts");
    }
    assert!(text.contains("\"base:vault_lamp_lit\""));
}

#[test]
fn board_page_starts_a_game_and_draws_the_grid() {
    use mw_packs::{describe_site, pack_sites, site_action, SitePage};
    use mw_runtime::{RawCmd, WorldConfig};

    let mut sim = pack_sites().modules.build(WorldConfig::default()).unwrap();
    let id = mw_mod_blocks::puzzles::site::PUZZLE_ID;
    let mut ops = 0;
    let mut send = |sim: &mut mw_runtime::World, text: String| {
        ops += 1;
        let cmd = RawCmd {
            player: 1,
            op: ops,
            expected_revision: sim.revision(id).unwrap(),
            target: id.to_owned(),
            payload: text.into_bytes(),
        };
        sim.submit(cmd).unwrap();
    };
    let pos = [3, 70, -4];
    send(&mut sim, "place 3 70 -4 sweep".into());
    let page = describe_site(&sim, pos).unwrap();
    assert_eq!(page.kind, "puzzle_sweep");
    assert_eq!(page.actions.len(), 1, "开局前只有开局按钮");
    let start = site_action(&sim, pos, "puzzle_start").unwrap();
    send(&mut sim, format!("start 3 70 -4 {}", start.args));
    let page = describe_site(&sim, pos).unwrap();
    let keys: Vec<&str> = page.actions.iter().map(|a| a.key.as_ref()).collect();
    assert_eq!(keys.len(), 26, "25 格加模式按钮");
    assert_eq!(keys[0], "cell:0:");
    assert_eq!(keys[24], "cell:24:");
    assert_eq!(keys[25], "puzzle_mode_reveal");
    let wire = SitePage::decode(&page.encode()).unwrap();
    assert_eq!(wire.actions.len(), 26);
}
