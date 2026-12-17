use std::{fs::File, io::BufWriter, path::Path, sync::mpsc};
use wgpu::*;

pub fn texture(device: &Device, size: [u32; 2]) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: Some("snapshot"),
        size: Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba8Unorm,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

pub fn save(device: &Device, queue: &Queue, image: &Texture, path: &Path) -> Result<(), String> {
    let width = image.width();
    let height = image.height();
    let row = 4 * width;
    let pitch = row.next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&BufferDescriptor {
        label: None,
        size: u64::from(height) * u64::from(pitch),
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        image.as_image_copy(),
        TexelCopyBufferInfo {
            buffer: &buffer,
            layout: TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(pitch),
                rows_per_image: None,
            },
        },
        image.size(),
    );
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    let (tx, rx) = mpsc::channel();
    slice.map_async(MapMode::Read, move |result| {
        let _ = tx.send(result);
    });
    device.poll(Maintain::Wait);
    rx.recv()
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    let mut pixels = Vec::with_capacity((row * height) as usize);
    for line in slice.get_mapped_range().chunks_exact(pitch as usize) {
        pixels.extend_from_slice(&line[..row as usize]);
    }
    buffer.unmap();
    let file = File::create(path).map_err(|e| e.to_string())?;
    let mut png = png::Encoder::new(BufWriter::new(file), width, height);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header()
        .and_then(|mut out| out.write_image_data(&pixels))
        .map_err(|e| e.to_string())
}
