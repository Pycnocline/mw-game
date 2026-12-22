//! 六通道混音增益、失焦静音、冷却覆盖、距离衰减、回退链防环与枚举适配测试。

use mw_audio::{
    attenuation, is_valid_sound_id, Backend, Category, Channel, Cue, Mixer, Recorder, Sound,
    SoundDef, SoundRegistry, SoundTable, Surface,
};

fn def(id: &str, channel: Channel, cooldown_ms: u32, max_distance: Option<f32>) -> SoundDef {
    SoundDef {
        id: id.to_string(),
        channel,
        cooldown_ms,
        max_distance,
        fallback_id: None,
    }
}

#[test]
fn six_channel_gains_category_mapping_and_unfocused_mute() {
    assert_eq!(Channel::ALL.len(), 6);
    for ch in Channel::ALL {
        assert_eq!(Channel::from_key(ch.key()), Some(ch));
    }
    assert_eq!(Channel::from_key("unknown"), None);

    assert_eq!(Category::Movement.channel(), Channel::Movement);
    assert_eq!(Category::Blocks.channel(), Channel::Blocks);
    assert_eq!(Category::Player.channel(), Channel::Creatures);
    assert_eq!(Category::Ui.channel(), Channel::Ui);

    let mut mixer = Mixer::new(SoundTable::default());
    mixer.set_master(0.8);
    mixer.set_channel(Channel::Music, 0.25);
    mixer.set_channel(Channel::Ambient, 0.5);
    mixer.set_category(Category::Player, 0.75);
    mixer.set_channel(Channel::Ui, f32::NAN);

    assert!((mixer.effective_gain(Channel::Music) - 0.2).abs() < 1e-6);
    assert!((mixer.effective_gain(Channel::Ambient) - 0.4).abs() < 1e-6);
    assert!((mixer.effective_gain(Channel::Creatures) - 0.6).abs() < 1e-6);
    assert_eq!(mixer.effective_gain(Channel::Ui), 0.0);

    // 失焦静音开关
    mixer.set_mute_unfocused(true);
    mixer.set_focused(false);
    assert!(!mixer.focused());
    assert!(mixer.mute_unfocused());
    for ch in Channel::ALL {
        assert_eq!(mixer.effective_gain(ch), 0.0);
    }
    assert!(mixer.submit(Cue::new(Sound::Hurt)).is_none());

    mixer.set_focused(true);
    let hurt = mixer
        .submit(Cue::new(Sound::Hurt))
        .expect("聚焦时应恢复发声");
    assert_eq!(hurt.sound, Some(Sound::Hurt));
    assert_eq!(hurt.id, "base:hurt");
    assert_eq!(hurt.channel, Channel::Creatures);
    assert!((0.48..=0.6).contains(&hurt.volume));

    // NaN 总音量收敛为 0
    mixer.set_master(f32::NAN);
    assert_eq!(mixer.effective_gain(Channel::Music), 0.0);
}

#[test]
fn sound_enum_adapter_shares_mixer_path_with_pack_sounds() {
    assert_eq!(Sound::Step(Surface::Stone).id(), "base:step.stone");
    assert_eq!(Sound::Step(Surface::Stone).channel(), Channel::Movement);
    assert_eq!(Sound::Dig(Surface::Wood).id(), "base:dig.wood");
    assert_eq!(Sound::Dig(Surface::Wood).channel(), Channel::Blocks);
    assert_eq!(Sound::Hurt.id(), "base:hurt");
    assert_eq!(Sound::Hurt.channel(), Channel::Creatures);
    assert_eq!(Sound::Click.id(), "base:click");
    assert_eq!(Sound::Click.channel(), Channel::Ui);

    let table = SoundTable::parse("step.stone = s.wav\npack_a:press = p.wav\n");
    let mut mixer = Mixer::new(table);
    mixer
        .registry_mut()
        .register(def("pack_a:press", Channel::Blocks, 50, Some(10.0)))
        .unwrap();
    mixer.set_channel(Channel::Blocks, 0.5);

    let mut rec = Recorder::default();
    assert!(mixer.emit(Cue::new(Sound::Step(Surface::Stone)), &mut rec));
    assert!(mixer.emit_id("pack_a:press", Channel::Blocks, None, 1.0, 1.2, &mut rec));
    assert_eq!(rec.played.len(), 2);

    assert_eq!(rec.played[0].sound, Some(Sound::Step(Surface::Stone)));
    assert_eq!(rec.played[0].id, "base:step.stone");
    assert_eq!(rec.played[0].file.as_deref(), Some("s.wav"));

    assert_eq!(rec.played[1].sound, None);
    assert_eq!(rec.played[1].id, "pack_a:press");
    assert_eq!(rec.played[1].channel, Channel::Blocks);
    assert_eq!(rec.played[1].file.as_deref(), Some("p.wav"));
    assert!((0.4..=0.5).contains(&rec.played[1].volume));
    assert!((1.12..=1.28).contains(&rec.played[1].pitch));

    // 后端默认 take_notice 返回 None
    let b: &mut dyn Backend = &mut rec;
    assert!(b.take_notice().is_none());
}

#[test]
fn per_sound_cooldown_overrides_default() {
    let mut mixer = Mixer::new(SoundTable::default());
    mixer
        .registry_mut()
        .register(def("pack_b:fast", Channel::Ui, 20, None))
        .unwrap();
    mixer
        .registry_mut()
        .register(def("pack_b:slow", Channel::Ui, 200, None))
        .unwrap();

    assert!(mixer.submit_def("pack_b:fast", None, 1.0, 1.0).is_some());
    assert!(mixer.submit_def("pack_b:slow", None, 1.0, 1.0).is_some());

    mixer.tick(30);
    assert!(
        mixer.submit_def("pack_b:fast", None, 1.0, 1.0).is_some(),
        "自定义短冷却 20ms 应允许在 30ms 后再次触发"
    );
    assert!(
        mixer.submit_def("pack_b:slow", None, 1.0, 1.0).is_none(),
        "自定义长冷却 200ms 在 30ms 后仍应拦截"
    );

    mixer.tick(180);
    assert!(mixer.submit_def("pack_b:slow", None, 1.0, 1.0).is_some());
    assert!(mixer.submit_def("pack_b:missing", None, 1.0, 1.0).is_none());
}

#[test]
fn linear_distance_attenuation_respects_listener_and_max_distance() {
    assert_eq!(attenuation(None, Some([0.0, 0.0, 0.0]), Some(10.0)), 1.0);
    assert_eq!(attenuation(Some([5.0, 0.0, 0.0]), None, Some(10.0)), 1.0);
    assert_eq!(
        attenuation(Some([5.0, 0.0, 0.0]), Some([0.0, 0.0, 0.0]), None),
        1.0
    );
    assert_eq!(
        attenuation(Some([0.0, 0.0, 0.0]), Some([0.0, 0.0, 0.0]), Some(10.0)),
        1.0
    );
    assert!(
        (attenuation(Some([5.0, 0.0, 0.0]), Some([0.0, 0.0, 0.0]), Some(10.0)) - 0.5).abs() < 1e-6
    );
    assert_eq!(
        attenuation(Some([10.0, 0.0, 0.0]), Some([0.0, 0.0, 0.0]), Some(10.0)),
        0.0
    );
    assert_eq!(
        attenuation(Some([15.0, 0.0, 0.0]), Some([0.0, 0.0, 0.0]), Some(10.0)),
        0.0
    );
    assert_eq!(
        attenuation(Some([0.0, 0.0, 0.0]), Some([0.0, 0.0, 0.0]), Some(0.0)),
        0.0
    );

    let mut mixer = Mixer::new(SoundTable::default());
    mixer
        .registry_mut()
        .register(def("base:dig.stone", Channel::Blocks, 80, Some(10.0)))
        .unwrap();
    mixer.set_listener(Some([0.0, 0.0, 0.0]));

    let far = mixer.submit(Cue::new(Sound::Dig(Surface::Stone)).at([12.0, 0.0, 0.0]));
    assert!(far.is_none(), "超出最大听距应静音拦截");

    let mid = mixer
        .submit(Cue::new(Sound::Dig(Surface::Stone)).at([5.0, 0.0, 0.0]))
        .expect("半距应按线性衰减一半");
    assert!((0.4..=0.5).contains(&mid.volume));
}

#[test]
fn registry_validation_and_cycle_safe_fallback_resolution() {
    assert!(is_valid_sound_id("base:step.stone"));
    assert!(is_valid_sound_id("pack_alpha:machine/press.hit"));
    for bad in [
        "", "step", ":a", "a:", "a:b:c", "A:b", "a:x..y", "a:/x", "a:x/",
    ] {
        assert!(!is_valid_sound_id(bad), "应拒绝非法 ID: {bad}");
    }

    let mut reg = SoundRegistry::new();
    reg.register(def("base:step.stone", Channel::Movement, 80, None))
        .unwrap();
    let mut iron = def("pack:step.iron", Channel::Movement, 80, None);
    iron.fallback_id = Some("base:step.stone".into());
    reg.register(iron).unwrap();

    // 重复 ID、自回退、非法回退与非法距离都应拒绝
    assert!(reg
        .register(def("base:step.stone", Channel::Movement, 80, None))
        .is_err());
    let mut self_loop = def("pack:self", Channel::Ui, 80, None);
    self_loop.fallback_id = Some("pack:self".into());
    assert!(reg.register(self_loop).is_err());
    let mut bad_fb = def("pack:bad_fb", Channel::Ui, 80, None);
    bad_fb.fallback_id = Some("not-namespaced".into());
    assert!(reg.register(bad_fb).is_err());
    assert!(reg
        .register(def("pack:neg_dist", Channel::Ambient, 80, Some(-1.0)))
        .is_err());
    assert!(reg
        .register(def("pack:nan_dist", Channel::Ambient, 80, Some(f32::NAN)))
        .is_err());

    // 环回回退：a -> b -> a
    let mut a = def("cycle:a", Channel::Ui, 80, None);
    a.fallback_id = Some("cycle:b".into());
    let mut b = def("cycle:b", Channel::Ui, 80, None);
    b.fallback_id = Some("cycle:a".into());
    reg.register(a).unwrap();
    reg.register(b).unwrap();

    let table = SoundTable::parse("step.stone = stone_1.wav\n");
    assert_eq!(
        reg.resolve_file("pack:step.iron", &table, 0).as_deref(),
        Some("stone_1.wav"),
        "应沿 fallback_id 解析到 base:step.stone 并匹配旧键 step.stone"
    );
    assert_eq!(reg.resolve_file("cycle:a", &table, 0), None);
    assert_eq!(
        reg.resolve_chain("cycle:a")
            .iter()
            .map(|d| d.id.as_str())
            .collect::<Vec<_>>(),
        vec!["cycle:a", "cycle:b"]
    );

    let mut mixer = Mixer::new(table);
    mixer.set_registry(reg);
    assert!(mixer.has_sound("pack:step.iron"));
    assert!(!mixer.has_sound("cycle:a"));
    let play = mixer
        .submit_def("pack:step.iron", None, 1.0, 1.0)
        .expect("回退链应找到资源");
    assert_eq!(play.file.as_deref(), Some("stone_1.wav"));
}
