//! 请求标记互不重复，且只有带票据的请求暴露票据。

use super::*;

#[test]
fn only_ticketed_requests_expose_a_ticket() {
    let mut scene = crate::sync::REQUEST.to_vec();
    scene.extend([5; 32]);
    assert_eq!(ticket_of(&scene), Some([5; 32]));
    assert_eq!(ticket_of(REQUEST), None);
    assert_eq!(ticket_of(&crate::sync::ACTOR_REQUEST[..]), None);
    let mut actors = crate::sync::ACTOR_REQUEST.to_vec();
    actors.extend([6; 32]);
    assert_eq!(ticket_of(&actors), Some([6; 32]), "生物同步请求带票据");
    assert_eq!(ticket_of(&scene[..20]), None);
    let tags = [
        crate::authority::INTEREST_REQUEST,
        crate::sync::batch::BATCH_REQUEST,
        crate::authority::SPAWN_REQUEST,
        crate::authority::QUERY_REQUEST,
        crate::authority::PRESENCE_REQUEST,
        crate::authority::WILDLIFE_REQUEST,
        crate::sync::PARTITION_REQUEST,
        crate::authority::CMD_REQUEST,
        crate::authority::ROSTER_REQUEST,
        crate::authority::INV_REQUEST,
        crate::authority::CHEST_REQUEST,
        crate::authority::FACTORY_REQUEST,
        crate::authority::VAULT_REQUEST,
        crate::authority::CARGO_REQUEST,
        crate::authority::DECKS_REQUEST,
        crate::authority::DEATH_REQUEST,
        crate::authority::news::NEWS_REQUEST,
        crate::authority::REQUIREMENTS_REQUEST,
        crate::authority::CHAT_SEND_REQUEST,
        crate::authority::CHAT_POLL_REQUEST,
        crate::authority::SERVER_CMD_REQUEST,
    ];
    for (i, a) in tags.iter().enumerate() {
        assert!(!tags[i + 1..].contains(a), "请求标记重复：{a:?}");
    }
    for tag in tags {
        let mut request = tag.to_vec();
        request.extend([7; 32]);
        assert_eq!(ticket_of(&request), Some([7; 32]), "{tag:?}");
        assert_eq!(ticket_of(&request[..35]), None);
    }
}
