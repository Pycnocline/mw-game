//! 音频设置兼容性、增益计算与声音登记表测试。

use mw_ui::settings::audio::{AudioSettings, SoundChannel, SoundDef, SoundRegistry};
use mw_ui::settings::Settings;

fn sound(id: &str, channel: SoundChannel, fallback_id: Option<&str>) -> SoundDef {
    SoundDef {
        id: id.to_string(),
        channel,
        cooldown_ms: 80,
        max_distance: Some(16.0),
        fallback_id: fallback_id.map(str::to_string),
    }
}

#[test]
fn legacy_json_loads_with_default_audio_settings() {
    let settings = Settings::from_json(r#"{"master_volume": 0.5}"#).expect("旧设置应可读取");
    assert_eq!(settings.master_volume, 0.5);
    assert_eq!(settings.audio, AudioSettings::default());
    for ch in SoundChannel::ALL {
        assert_eq!(settings.audio.channel_volume(ch), 1.0);
        assert!(!ch.key().is_empty());
        assert!(!ch.label().is_empty());
    }
    assert!(!settings.audio.mute_unfocused);

    let json = settings.to_json();
    let round_trip = Settings::from_json(&json).expect("序列化结果应可回读");
    assert_eq!(round_trip, settings);
}

#[test]
fn clamps_out_of_range_and_nan_volumes() {
    let raw = AudioSettings {
        music: -0.2,
        ambient: 1.8,
        blocks: f32::NAN,
        movement: f32::INFINITY,
        creatures: f32::NEG_INFINITY,
        ui: 0.4,
        mute_unfocused: true,
    };
    let clamped = raw.clamped();
    assert_eq!(clamped.music, 0.0);
    assert_eq!(clamped.ambient, 1.0);
    assert_eq!(clamped.blocks, 0.0);
    assert_eq!(clamped.movement, 1.0);
    assert_eq!(clamped.creatures, 0.0);
    assert_eq!(clamped.ui, 0.4);
    assert!(clamped.mute_unfocused);

    let mut via_settings = Settings {
        audio: raw,
        ..Settings::default()
    };
    via_settings = via_settings.clamped();
    assert_eq!(via_settings.audio, clamped);

    let mut setter = AudioSettings::default();
    setter.set_channel_volume(SoundChannel::Music, 2.5);
    setter.set_channel_volume(SoundChannel::Ui, f32::NAN);
    assert_eq!(setter.channel_volume(SoundChannel::Music), 1.0);
    assert_eq!(setter.channel_volume(SoundChannel::Ui), 0.0);
}

#[test]
fn effective_gain_respects_master_channel_and_focus() {
    let mut audio = AudioSettings::default();
    audio.set_channel_volume(SoundChannel::Blocks, 0.5);
    audio.mute_unfocused = true;

    assert!((audio.effective_gain(0.8, SoundChannel::Blocks, true) - 0.4).abs() < 1e-6);
    assert_eq!(audio.effective_gain(0.8, SoundChannel::Blocks, false), 0.0);
    assert_eq!(audio.effective_gain(f32::NAN, SoundChannel::Ui, true), 0.0);
    assert_eq!(audio.effective_gain(2.0, SoundChannel::Ui, true), 1.0);

    audio.mute_unfocused = false;
    assert!((audio.effective_gain(0.8, SoundChannel::Blocks, false) - 0.4).abs() < 1e-6);
}

#[test]
fn registry_accepts_pack_sounds_and_rejects_invalid_or_duplicate_ids() {
    let mut reg = SoundRegistry::new();
    assert!(reg.is_empty());

    reg.register(sound("base:step.stone", SoundChannel::Movement, None))
        .expect("合法基础音效应注册成功");
    reg.register(sound(
        "pack_alpha:machine/press.hit",
        SoundChannel::Blocks,
        Some("base:step.stone"),
    ))
    .expect("合法玩法包音效应注册成功");
    assert_eq!(reg.len(), 2);
    assert!(!reg.is_empty());
    assert!(reg.get("pack_alpha:machine/press.hit").is_some());
    assert!(reg.get("missing:sound").is_none());

    // 重复 ID
    assert!(reg
        .register(sound("base:step.stone", SoundChannel::Movement, None))
        .is_err());

    // 非法 ID
    for bad in [
        "",
        "step.stone",
        ":step",
        "base:",
        "base:a:b",
        "Base:step",
        "base:step stone",
        "base:a..b",
        "base:/step",
        "base:step/",
    ] {
        assert!(
            reg.register(sound(bad, SoundChannel::Ui, None)).is_err(),
            "应拒绝非法 ID: {bad}"
        );
    }

    // 自回退与非法回退 ID
    assert!(reg
        .register(sound("base:loop", SoundChannel::Ui, Some("base:loop")))
        .is_err());
    assert!(reg
        .register(sound(
            "base:bad_fb",
            SoundChannel::Ui,
            Some("not-namespaced")
        ))
        .is_err());

    // 非法最大距离
    let mut neg = sound("base:neg", SoundChannel::Ambient, None);
    neg.max_distance = Some(-1.0);
    assert!(reg.register(neg).is_err());

    let mut nan = sound("base:nan", SoundChannel::Ambient, None);
    nan.max_distance = Some(f32::NAN);
    assert!(reg.register(nan).is_err());
}

#[test]
fn resolve_chain_follows_fallbacks_and_breaks_cycles() {
    let mut reg = SoundRegistry::new();
    reg.register(sound("base:step", SoundChannel::Movement, None))
        .unwrap();
    reg.register(sound(
        "pack:step.iron",
        SoundChannel::Movement,
        Some("base:step"),
    ))
    .unwrap();
    reg.register(sound(
        "pack:step.alloy",
        SoundChannel::Movement,
        Some("pack:step.iron"),
    ))
    .unwrap();

    let ids: Vec<&str> = reg
        .resolve_chain("pack:step.alloy")
        .into_iter()
        .map(|d| d.id.as_str())
        .collect();
    assert_eq!(ids, vec!["pack:step.alloy", "pack:step.iron", "base:step"]);

    // 环回回退：a -> b -> a
    reg.register(sound("cycle:a", SoundChannel::Ui, Some("cycle:b")))
        .unwrap();
    reg.register(sound("cycle:b", SoundChannel::Ui, Some("cycle:a")))
        .unwrap();
    let cycle_ids: Vec<&str> = reg
        .resolve_chain("cycle:a")
        .into_iter()
        .map(|d| d.id.as_str())
        .collect();
    assert_eq!(cycle_ids, vec!["cycle:a", "cycle:b"]);

    // 指向未注册回退时停在已存在的最后一个定义
    reg.register(sound("orphan:a", SoundChannel::Ui, Some("orphan:missing")))
        .unwrap();
    let orphan_ids: Vec<&str> = reg
        .resolve_chain("orphan:a")
        .into_iter()
        .map(|d| d.id.as_str())
        .collect();
    assert_eq!(orphan_ids, vec!["orphan:a"]);
    assert!(reg.resolve_chain("unknown:x").is_empty());
}

#[test]
fn settings_page_audio_tab_exposes_six_channels_and_mute_unfocused() {
    use mw_items::PlayerInv;
    use mw_ui::settings::Field;
    use mw_ui::{Button, DrawCmd, DrawList, Key, Settings, Ui, UiAction, UiEvent};

    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let data = mw_ui::Data {
        items: &items,
        recipes: &recipes,
    };
    let mut player = PlayerInv::new();
    let size = (800.0, 600.0);
    let mut ui = Ui::new(size, Settings::default());

    ui.event(&UiEvent::Key(Key::Escape), &data, &mut player, None);
    let mut list = DrawList::default();
    ui.draw(&data, &player, None, &mut list);
    assert!(ui.pauses_game());

    let find = |dl: &DrawList, label: &str| -> (f32, f32) {
        dl.cmds
            .iter()
            .find_map(|c| match c {
                DrawCmd::Text { x, y, text, .. } if text == label => Some((*x, *y)),
                _ => None,
            })
            .unwrap_or_else(|| panic!("缺少文本：{label}"))
    };
    let click = |ui: &mut Ui, p: &mut PlayerInv, x: f32, y: f32| -> Vec<UiAction> {
        ui.event(&UiEvent::Move { x, y }, &data, p, None);
        let a = ui.event(
            &UiEvent::Press {
                button: Button::Left,
                shift: false,
            },
            &data,
            p,
            None,
        );
        ui.event(
            &UiEvent::Release {
                button: Button::Left,
            },
            &data,
            p,
            None,
        );
        a
    };

    let (sx, sy) = find(&list, "设置");
    click(&mut ui, &mut player, sx, sy + 8.0);
    let mut list = DrawList::default();
    ui.draw(&data, &player, None, &mut list);

    let (tx, ty) = find(&list, "声音");
    click(&mut ui, &mut player, tx, ty + 8.0);
    let mut list = DrawList::default();
    ui.draw(&data, &player, None, &mut list);

    for expected in [
        "总音量",
        "失焦静音",
        "音乐",
        "环境音",
        "方块",
        "移动",
        "生物",
        "界面",
    ] {
        let (_, cy) = list
            .cmds
            .iter()
            .rev()
            .find_map(|c| match c {
                DrawCmd::Text { x, y, text, .. } if text == expected => Some((*x, *y)),
                _ => None,
            })
            .unwrap_or_else(|| panic!("缺少文本：{expected}"));
        assert!(cy > ty, "{expected} 应位于页签下方内容区");
    }

    assert!(Settings::is_toggle(Field::MuteUnfocused));
    let (mx, my) = find(&list, "失焦静音");
    let actions = click(&mut ui, &mut player, mx + 10.0, my + 8.0);
    assert!(matches!(
        actions.as_slice(),
        [UiAction::SettingsChanged(s)] if s.audio.mute_unfocused
    ));
    assert!(ui.settings.audio.mute_unfocused);

    // 拖动音乐滑条到最左侧（0%）
    let (music_x, music_y) = find(&list, "音乐");
    let actions = click(&mut ui, &mut player, music_x + 2.0, music_y + 18.0);
    assert!(matches!(actions.as_slice(), [UiAction::SettingsChanged(_)]));
    assert!(ui.settings.audio.music <= 0.1);
}
