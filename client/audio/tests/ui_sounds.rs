//! 界面交互音效（`click.*`）的确定性、峰值、回退、无抖动、冷却与空间旁路测试。

use mw_audio::{synth, Channel, Cue, Mixer, Recorder, Sound, SoundTable, Surroundings};

const UI_SOUNDS: [Sound; 6] = [
    Sound::Click,
    Sound::ClickBack,
    Sound::ClickTab,
    Sound::ClickToggle,
    Sound::ClickDenied,
    Sound::ClickTick,
];

#[test]
fn ui_cues_share_ui_channel_and_dot_hierarchy_keys() {
    let expected = [
        ("click", "base:click"),
        ("click.back", "base:click.back"),
        ("click.tab", "base:click.tab"),
        ("click.toggle", "base:click.toggle"),
        ("click.denied", "base:click.denied"),
        ("click.tick", "base:click.tick"),
    ];
    for (sound, (key, id)) in UI_SOUNDS.into_iter().zip(expected) {
        assert_eq!(sound.key(), key);
        assert_eq!(sound.id(), id);
        assert_eq!(sound.channel(), Channel::Ui);
    }
    let table = SoundTable::parse("click = click_1.wav\n");
    for sound in UI_SOUNDS {
        assert_eq!(
            table.files(&sound.key()),
            Some(&["click_1.wav".to_string()][..]),
            "{} 应回退到 click",
            sound.key()
        );
    }
}

#[test]
fn ui_synth_is_deterministic_bounded_and_distinct() {
    let mut clips = Vec::new();
    for sound in UI_SOUNDS {
        let key = sound.key();
        let a = synth::placeholder(&key);
        let b = synth::placeholder(&key);
        assert_eq!(a, b, "{key} 合成必须确定性");
        let peak = a.samples.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(peak > 0.05 && peak < 0.72, "{key} 峰值 {peak} 越界");
        clips.push((key, a));
    }
    for i in 0..clips.len() {
        for j in (i + 1)..clips.len() {
            assert_ne!(
                clips[i].1, clips[j].1,
                "{} 与 {} 波形应有区分",
                clips[i].0, clips[j].0
            );
        }
    }
    assert_eq!(
        synth::placeholder("click.unknown"),
        synth::placeholder("click")
    );
}

#[test]
fn ui_cues_disable_jitter_and_bypass_spatial_dsp() {
    let mut mixer = Mixer::new(SoundTable::parse("click = click_1.wav\n"));
    mixer.set_listener(Some([0.0, 0.0, 0.0]));
    mixer.set_surroundings(Surroundings {
        underwater: true,
        sheltered: true,
    });
    let mut rec = Recorder::default();
    for _ in 0..4 {
        mixer.tick(150);
        let cue = Cue::new(Sound::ClickToggle)
            .at([12.0, 0.0, 0.0])
            .pitch(1.08);
        assert!(mixer.emit(cue, &mut rec));
    }
    assert_eq!(rec.played.len(), 4);
    for p in &rec.played {
        assert_eq!(p.volume, 1.0, "界面音不应随机压低音量");
        assert!((p.pitch - 1.08).abs() < 1e-6, "界面音不应随机抖动音高");
        assert_eq!(p.space.pan, 0.0, "界面音不应做左右声像");
        assert_eq!(p.space.cutoff_hz, None, "界面音不应受水下低通影响");
        assert!(!p.space.room, "界面音不应带室内混响");
    }
}

#[test]
fn ui_cooldowns_prevent_starving_family_voice_cap() {
    let mut mixer = Mixer::new(SoundTable::default());
    let mut rec = Recorder::default();

    assert!(mixer.emit(Cue::new(Sound::Click), &mut rec));
    mixer.tick(40);
    assert!(
        !mixer.emit(Cue::new(Sound::Click), &mut rec),
        "50ms 冷却内拦截"
    );
    mixer.tick(10);
    assert!(mixer.emit(Cue::new(Sound::Click), &mut rec), "50ms 后放行");

    let mut mixer = Mixer::new(SoundTable::default());
    let mut rec = Recorder::default();
    assert!(mixer.emit(Cue::new(Sound::ClickDenied), &mut rec));
    mixer.tick(100);
    assert!(
        !mixer.emit(Cue::new(Sound::ClickDenied), &mut rec),
        "denied 120ms 冷却内拦截"
    );
    mixer.tick(20);
    assert!(
        mixer.emit(Cue::new(Sound::ClickDenied), &mut rec),
        "denied 120ms 后放行"
    );

    let mut mixer = Mixer::new(SoundTable::default());
    let mut rec = Recorder::default();
    let mut played = 0;
    for step in 0..20 {
        if step > 0 {
            mixer.tick(45);
        }
        played += usize::from(mixer.emit(Cue::new(Sound::ClickTick), &mut rec));
    }
    assert_eq!(
        played, 20,
        "45ms 节流配合 120ms 声部时长不应饿死 MAX_PER_FAMILY"
    );
}

#[test]
fn ui_cues_have_valid_wav_files_in_default_pack() {
    let pack = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs/default");
    let table = SoundTable::parse(&std::fs::read_to_string(pack.join("sounds.txt")).unwrap());
    for sound in UI_SOUNDS {
        let key = sound.key();
        let files = table
            .files(&key)
            .unwrap_or_else(|| panic!("默认包缺少 {key}"));
        for name in files {
            let bytes = std::fs::read(pack.join("sounds").join(name)).unwrap();
            let clip = synth::Clip::from_wav(&bytes).unwrap();
            let peak = clip.samples.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!(peak > 0.05 && peak < 0.72, "{name} 峰值 {peak} 越界");
        }
    }
}
