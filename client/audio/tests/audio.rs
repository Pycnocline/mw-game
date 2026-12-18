use mw_audio::{
    surface_of, synth, Backend, Category, Cue, Mixer, Recorder, Sound, SoundTable, Stepper, Surface,
};

#[test]
fn surfaces_follow_block_names() {
    assert_eq!(surface_of("base:stone"), Surface::Stone);
    assert_eq!(surface_of("base:grass_block"), Surface::Grass);
    assert_eq!(surface_of("base:ore_iron"), Surface::Metal);
    assert_eq!(surface_of("base:planks"), Surface::Wood);
    assert_eq!(surface_of("base:water"), Surface::Water);
    assert_eq!(surface_of("base:???"), Surface::Stone);
}

#[test]
fn table_falls_back_up_the_name_and_rotates_files() {
    let t = SoundTable::parse("# 注释\nstep = a.wav, b.wav\nstep.wood = w.wav\n坏行\n");
    assert_eq!(t.files("step.wood").unwrap(), ["w.wav"]);
    assert_eq!(t.files("step.stone").unwrap(), ["a.wav", "b.wav"]);
    assert_eq!(t.pick("step.stone", 3), Some("b.wav"));
    assert!(t.files("hurt").is_none());
}

#[test]
fn mixer_applies_cooldown_volume_and_voice_cap() {
    let mut m = Mixer::new(SoundTable::parse("dig = d.wav"));
    let mut rec = Recorder::default();
    let cue = Cue::new(Sound::Dig(Surface::Stone)).volume(0.5);
    assert!(m.emit(cue, &mut rec));
    assert!(!m.emit(cue, &mut rec), "冷却内不重复");
    m.tick(100);
    assert!(m.emit(cue, &mut rec));
    assert_eq!(rec.played[0].file.as_deref(), Some("d.wav"));
    assert!((rec.played[0].volume - 0.5).abs() < 1e-6);

    m.set_category(Category::Blocks, 0.0);
    m.tick(100);
    assert!(!m.emit(cue, &mut rec), "分类静音");

    let mut m = Mixer::new(SoundTable::default());
    let surfaces = [
        Surface::Stone,
        Surface::Dirt,
        Surface::Grass,
        Surface::Sand,
        Surface::Wood,
        Surface::Metal,
        Surface::Glass,
        Surface::Water,
    ];
    let mut n = 0;
    for s in surfaces {
        for mk in [Sound::Step, Sound::Dig, Sound::Place] {
            n += usize::from(m.emit(Cue::new(mk(s)), &mut rec));
        }
    }
    assert_eq!(n, 16, "同时最多 16 个声音");
}

#[test]
fn stepper_steps_by_distance_and_stays_quiet_in_the_air() {
    let mut s = Stepper::default();
    let mut steps = 0;
    for _ in 0..100 {
        steps += usize::from(s.update(0.1, true, false, false, Surface::Stone).is_some());
    }
    assert_eq!(steps, 5, "走 10 格，步幅 1.7 约 5 步");
    assert!(s.update(5.0, false, false, false, Surface::Stone).is_none());
    let quiet = Stepper::default()
        .update(2.0, true, false, true, Surface::Grass)
        .unwrap();
    assert!(quiet.volume < 0.3, "潜行很轻");
}

#[test]
fn placeholder_sounds_are_deterministic_and_non_silent() {
    for key in [
        "step.stone",
        "dig.wood",
        "break.glass",
        "hurt",
        "death",
        "eat",
        "click",
        "splash",
        "land",
    ] {
        let a = synth::placeholder(key);
        assert_eq!(a, synth::placeholder(key));
        assert!(a.samples.iter().any(|v| v.abs() > 0.01), "{key} 不应是静音");
        assert!(a.samples.iter().all(|v| v.abs() <= 1.0));
    }
    assert_ne!(
        synth::placeholder("step.stone"),
        synth::placeholder("step.dirt")
    );
    let a = synth::placeholder("hurt");
    assert!(synth::repitch(&a, 2.0).samples.len() < a.samples.len());
}

#[test]
fn recorder_is_a_backend() {
    let mut r = Recorder::default();
    let b: &mut dyn Backend = &mut r;
    let mut m = Mixer::new(SoundTable::default());
    m.emit(Cue::new(Sound::Hurt), b);
    assert_eq!(r.played.len(), 1);
}

#[test]
fn wav_round_trips_and_rejects_garbage() {
    let clip = synth::placeholder("step.stone");
    let back = mw_audio::synth::Clip::from_wav(&clip.to_wav()).unwrap();
    assert_eq!(back.rate, clip.rate);
    assert_eq!(back.samples.len(), clip.samples.len());
    assert!(back
        .samples
        .iter()
        .zip(&clip.samples)
        .all(|(a, b)| (a - b).abs() < 1e-3));
    assert!(mw_audio::synth::Clip::from_wav(b"nope").is_err());
}

#[test]
fn committed_default_pack_matches_the_generator() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs/default");
    let files = mw_audio::pack::default_pack();
    assert!(files.len() > 40);
    for (path, bytes) in files {
        let on_disk = std::fs::read(root.join(&path)).unwrap_or_default();
        let hint =
            "与生成器不一致：cargo run -p mw-audio --example gen_pack -- assets/packs/default";
        if path.ends_with(".wav") {
            // 浮点函数在不同平台上末位可能不同，按采样近似比较，容差约 3 个量化级。
            let a = mw_audio::synth::Clip::from_wav(&on_disk)
                .unwrap_or_else(|e| panic!("{path} 读不了：{e}"));
            let b = mw_audio::synth::Clip::from_wav(&bytes).unwrap();
            assert_eq!(
                (a.rate, a.samples.len()),
                (b.rate, b.samples.len()),
                "{path} {hint}"
            );
            assert!(
                a.samples
                    .iter()
                    .zip(&b.samples)
                    .all(|(x, y)| (x - y).abs() < 1e-4),
                "{path} {hint}"
            );
        } else {
            // Windows 检出时换行可能变成 CRLF，按文本比较。
            let text = |b: &[u8]| String::from_utf8_lossy(b).replace("\r\n", "\n");
            assert!(text(&on_disk) == text(&bytes), "{path} {hint}");
        }
    }
    let table = SoundTable::parse(&std::fs::read_to_string(root.join("sounds.txt")).unwrap());
    for key in mw_audio::pack::keys() {
        assert!(table.files(&key).is_some(), "{key}");
    }
}
