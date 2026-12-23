use super::pack_load::*;
use mw_scene::voxel::glow::Soaks;
use std::path::{Path, PathBuf};

fn default_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs/default")
}

fn write_png(path: &Path, size: u32, rgba: [u8; 4]) {
    let file = std::fs::File::create(path).unwrap();
    let mut enc = png::Encoder::new(file, size, size);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .unwrap()
        .write_image_data(&rgba.repeat((size * size) as usize))
        .unwrap();
}

/// A one-block pack: `base:stone` shows `stone.png` in the given colour.
fn tiny_pack(tag: &str, tile: u32, colour: Option<[u8; 4]>) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mw-pack-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("textures/block")).unwrap();
    std::fs::write(
        dir.join("pack.json"),
        format!(r#"{{"format_version":1,"id":"{tag}","name":"{tag}","tile_size":{tile}}}"#),
    )
    .unwrap();
    std::fs::write(
        dir.join("blocks.json"),
        r#"{"blocks":{"base:stone":{"model":"faces","faces":{"all":"stone"}}}}"#,
    )
    .unwrap();
    if let Some(c) = colour {
        write_png(&dir.join("textures/block/stone.png"), tile, c);
    }
    dir
}

fn stone() -> Vec<(String, [u16; 6])> {
    vec![("base:stone".into(), [0; 6])]
}

#[test]
fn default_pack_builds_a_full_tile_set() {
    let stack = PackStack::new(vec![load_dir(&default_dir()).unwrap()]);
    let blocks: Vec<(String, [u16; 6])> = ["base:grass", "base:stone", "base:water", "base:leaves"]
        .iter()
        .enumerate()
        .map(|(i, n)| {
            (
                n.to_string(),
                [
                    i as u16 * 3,
                    i as u16 * 3,
                    i as u16 * 3 + 1,
                    i as u16 * 3 + 2,
                    i as u16 * 3,
                    i as u16 * 3,
                ],
            )
        })
        .collect();
    let (set, log) = stack.build_tiles(&blocks, (0.6, 0.5));
    assert!(set.is_valid(), "layers must be square RGBA of one size");
    // 叶簇贴图画 2×2 格，为留住它的细节，整套贴图按两倍边长装入。
    assert_eq!((set.size, set.layers.len()), (32, 12));
    assert!(log.is_empty(), "{log:?}");
    let grass_top = &set.layers[1];
    assert!(grass_top[1] > grass_top[0], "grass top is tinted green");
}

#[test]
fn later_pack_overrides_and_smaller_tiles_scale_up() {
    let base = tiny_pack("base", 16, Some([10, 20, 30, 255]));
    let top = tiny_pack("top", 32, Some([200, 100, 50, 255]));
    let stack = PackStack::new(vec![load_dir(&base).unwrap(), load_dir(&top).unwrap()]);
    let (set, log) = stack.build_tiles(&stone(), (0., 0.));
    assert!(log.is_empty());
    assert_eq!(
        (set.size, &set.layers[0][..4]),
        (32, &[200, 100, 50, 255][..])
    );
    let only_base = PackStack::new(vec![load_dir(&base).unwrap()]);
    assert_eq!(
        &only_base.build_tiles(&stone(), (0., 0.)).0.layers[0][..4],
        &[10, 20, 30, 255]
    );
}

#[test]
fn missing_texture_block_and_slot_show_the_checker_and_log() {
    let empty = tiny_pack("empty", 16, None);
    let stack = PackStack::new(vec![load_dir(&empty).unwrap()]);
    let blocks = vec![
        ("base:stone".to_string(), [0u16; 6]),
        ("base:unknown".to_string(), [2u16; 6]),
    ];
    let (set, log) = stack.build_tiles(&blocks, (0., 0.));
    assert_eq!(set.layers.len(), 3);
    assert!(
        set.layers.iter().all(|l| l[..4] == [255, 0, 255, 255]),
        "slot 1 unclaimed is also the checker"
    );
    assert_eq!(log.len(), 2, "{log:?}");
}

#[test]
fn bad_directories_are_errors() {
    assert!(load_dir(Path::new("/nonexistent-pack")).is_err());
    let dir = tiny_pack("bad", 16, None);
    std::fs::write(
        dir.join("pack.json"),
        r#"{"format_version":9,"id":"x","name":"x","tile_size":16}"#,
    )
    .unwrap();
    assert!(load_dir(&dir).is_err());
}

#[test]
fn named_slots_load_a_texture_by_name_and_report_missing_ones() {
    let stack = PackStack::new(vec![load_dir(&default_dir()).unwrap()]);
    let named = vec![
        (1u16, "cable_t3_core".to_string()),
        (2, "no_such_texture".to_string()),
    ];
    let (set, log) = stack.build_tiles_named(&[], &named, (0.5, 0.5));
    assert_eq!(set.layers.len(), 3);
    assert_ne!(set.layers[1], set.layers[2]);
    assert!(log.iter().any(|m| m.contains("no_such_texture")));
    assert!(!log.iter().any(|m| m.contains("cable_t3_core")));
}

#[test]
fn cloth_soaks_up_rain_but_the_wood_of_a_bed_does_not() {
    let stack = PackStack::new(vec![load_dir(&default_dir()).unwrap()]);
    let names = [
        "blanket",
        "linen",
        "carpet_red",
        "curtain_cloth",
        "planks",
        "workbench_leg",
    ];
    let named: Vec<_> = (0u16..).zip(names.map(String::from)).collect();
    let (set, _) = stack.build_tiles_named(&[], &named, (0.5, 0.5));
    let soaks: Vec<_> = set.surfaces.iter().map(|s| s.soaks).collect();
    assert_eq!(
        soaks,
        [
            Soaks::Cloth,
            Soaks::Cloth,
            Soaks::Cloth,
            Soaks::Cloth,
            Soaks::No,
            Soaks::No
        ]
    );
}

#[test]
fn decoding_on_several_threads_matches_one_thread() {
    let dir = std::env::temp_dir().join(format!("mw-decode-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let files: Vec<(String, PathBuf)> = (0..150u8)
        .map(|i| {
            let path = dir.join(format!("t{i}.png"));
            write_png(&path, 4, [i, 0, 0, 255]);
            (format!("t{i}"), path)
        })
        .collect();
    std::fs::write(&files[40].1, b"not a png").unwrap();
    let one = decode_all(files.clone(), 1);
    let many = decode_all(files, 4);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(one.len(), 149);
    assert_eq!(many.len(), one.len());
    for (name, image) in &one {
        assert!(many[name].px == image.px, "{name}");
    }
}

#[test]
fn petals_let_light_through_like_their_flower() {
    let stack = PackStack::new(vec![load_dir(&default_dir()).unwrap()]);
    let named = [(0u16, "petals_clump".to_owned()), (1, "planks".to_owned())];
    let (set, _) = stack.build_tiles_named(&[], &named, (0.5, 0.5));
    let thin: Vec<_> = set.surfaces.iter().map(|s| s.translucency).collect();
    assert_eq!(thin, [128, 0], "花瓣不透光的话，逆光时一片漆黑");
}
