//! 物品和方块名的候选：标准名与显示名都能找到，选中后填标准名。

use mw_chat::names::Named;
use mw_chat::{Chat, ChatKey, Names};

fn chat(line: &str) -> Chat {
    let mut chat = Chat::default();
    chat.names = Names {
        items: vec![
            Named::new("tnt", "炸药"),
            Named::new("stone", "石头"),
            Named::new("stone_slab", "石半砖"),
        ],
        blocks: vec![Named::new("base:tnt", "炸药")],
    };
    chat.open(line);
    chat
}

fn lines(chat: &Chat) -> Vec<String> {
    chat.hints().0.into_iter().map(|h| h.line).collect()
}

#[test]
fn item_and_block_positions_list_names() {
    for line in [
        "/give 炸",
        "/give base:TN",
        "/give tnt",
        "/setblock 1 2 3 炸",
    ] {
        let found = lines(&chat(line));
        assert_eq!(found.len(), 1, "{line}");
        assert!(found[0].ends_with(" base:tnt"), "{line}: {found:?}");
    }
    assert_eq!(lines(&chat("/give @s 炸")), ["/give @s base:tnt"]);
    assert_eq!(lines(&chat("/give ")), ["/give @s"]);
    assert!(lines(&chat("/give tnt 6")).is_empty());
}

#[test]
fn tab_cycles_through_candidates_and_keeps_them_listed() {
    let mut chat = chat("/give 石");
    chat.key(ChatKey::Tab);
    assert_eq!(chat.line.text(), "/give base:stone");
    chat.key(ChatKey::Tab);
    assert_eq!(chat.line.text(), "/give base:stone_slab");
    let (hints, picked) = chat.hints();
    assert_eq!((hints.len(), picked), (2, Some(1)));
}

#[test]
fn a_single_candidate_is_filled_in_with_a_space() {
    let mut chat = chat("/give 炸药");
    chat.key(ChatKey::Tab);
    assert_eq!(chat.line.text(), "/give base:tnt ");
}

#[test]
fn names_stay_hidden_without_cheats() {
    let mut chat = chat("/give 炸");
    chat.restrict_privileged = true;
    assert!(lines(&chat).is_empty());
}
