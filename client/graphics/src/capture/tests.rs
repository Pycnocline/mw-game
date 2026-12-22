//! Screenshot tests: the pure row and channel handling, and the GPU path.

use super::*;

#[test]
fn rows_lose_their_padding_and_bgra_becomes_rgba() {
    let (w, h) = (3u32, 2u32);
    let pitch = padded_row(w) as usize;
    assert_eq!(pitch, 256);
    let mut data = vec![0xEEu8; pitch * h as usize];
    for y in 0..h as usize {
        for x in 0..w as usize {
            let at = y * pitch + 4 * x;
            data[at..at + 4].copy_from_slice(&[10 * x as u8, 20, 30 + y as u8, 255]);
        }
    }
    let rgba = rgba_rows(&data, w, h, false);
    assert_eq!(rgba.len(), 4 * 3 * 2);
    assert_eq!(&rgba[..4], &[0, 20, 30, 255]);
    assert_eq!(&rgba[16..20], &[10, 20, 31, 255]);
    let swapped = rgba_rows(&data, w, h, true);
    assert_eq!(&swapped[..4], &[30, 20, 0, 255]);
    assert_eq!(&swapped[20..24], &[31, 20, 20, 255]);
}

#[test]
fn only_blue_first_formats_are_swapped() {
    assert!(is_bgra(TextureFormat::Bgra8Unorm));
    assert!(is_bgra(TextureFormat::Bgra8UnormSrgb));
    assert!(!is_bgra(TextureFormat::Rgba8Unorm));
}

#[test]
fn a_written_png_reads_back_the_same_pixels() {
    let dir = std::env::temp_dir().join(format!("mw-shot-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("a.png");
    let rgba: Vec<u8> = (0..4 * 5 * 2).map(|i| i as u8).collect();
    write_png(&path, 5, 2, &rgba).unwrap();
    let mut decoder = png::Decoder::new(File::open(&path).unwrap());
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).unwrap();
    assert_eq!((info.width, info.height), (5, 2));
    assert_eq!(&buf[..40], &rgba[..]);
    assert!(write_png(&dir.join("no/such/dir.png"), 1, 1, &[0; 4]).is_err());
    std::fs::remove_dir_all(dir).ok();
}

/// A BGRA frame (the Windows surface format) goes through the whole async
/// path: copy, map without waiting, worker thread, PNG with RGBA channels.
#[test]
fn a_bgra_frame_is_saved_without_blocking_the_caller() {
    let Ok(screen) = crate::device::Screen::open(None, [4, 3], true, crate::UpscaleMethod::General)
    else {
        eprintln!("no graphics device, test skipped");
        return;
    };
    let (device, queue) = (&screen.device, &screen.queue);
    let image = device.create_texture(&TextureDescriptor {
        label: None,
        size: Extent3d {
            width: 5,
            height: 3,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Bgra8Unorm,
        usage: TextureUsages::COPY_DST | TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    // Blue first in memory: pixel (x, y) is b = 10x, g = 20, r = 30 + y.
    let bytes: Vec<u8> = (0..3u8)
        .flat_map(|y| (0..5u8).flat_map(move |x| [10 * x, 20, 30 + y, 255]))
        .collect();
    queue.write_texture(
        image.as_image_copy(),
        &bytes,
        TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(20),
            rows_per_image: None,
        },
        image.size(),
    );
    let mut encoder = device.create_command_encoder(&Default::default());
    let readback = Readback::record(device, &mut encoder, &image);
    queue.submit([encoder.finish()]);
    let dir = std::env::temp_dir().join(format!("mw-shot-gpu-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (good, bad) = (dir.join("a.png"), dir.join("missing/b.png"));
    let mut shots = Shots::default();
    shots.start(readback, good.clone());
    let mut results = Vec::new();
    for _ in 0..2000 {
        results.extend(shots.poll(device));
        if !results.is_empty() {
            break;
        }
        thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].0, good);
    assert!(results[0].1.is_ok(), "{:?}", results[0].1);
    let mut decoder = png::Decoder::new(File::open(&good).unwrap());
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).unwrap();
    assert_eq!((info.width, info.height), (5, 3));
    // Pixel (2, 1) read back as red 31, green 20, blue 20.
    let at = 4 * (5 + 2);
    assert_eq!(&buf[at..at + 4], &[31, 20, 20, 255]);
    // A path that cannot be written is a message, not a panic.
    let mut encoder = device.create_command_encoder(&Default::default());
    let second = Readback::record(device, &mut encoder, &image);
    queue.submit([encoder.finish()]);
    shots.start(second, bad.clone());
    let mut results = Vec::new();
    for _ in 0..2000 {
        results.extend(shots.poll(device));
        if !results.is_empty() {
            break;
        }
        thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(results[0].1.is_err());
    std::fs::remove_dir_all(dir).ok();
}
