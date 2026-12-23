//! 离屏读回保留原始精度，逐行去掉拷贝对齐用的填充。
use std::sync::mpsc;
use wgpu::*;

pub(super) struct Plane {
    buffer: Buffer,
    width: usize,
    stride: usize,
}

impl Plane {
    pub(super) fn copy(device: &Device, encoder: &mut CommandEncoder, image: &Texture) -> Self {
        let mut source = image.as_image_copy();
        if image.format().is_depth_stencil_format() {
            source.aspect = TextureAspect::DepthOnly;
        }
        let bytes = image
            .format()
            .block_copy_size(Some(source.aspect))
            .expect("单平面");
        let width = image.width() * bytes;
        let stride = width.next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = device.create_buffer(&BufferDescriptor {
            label: Some("sample readback"),
            size: u64::from(stride) * u64::from(image.height()),
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            source,
            TexelCopyBufferInfo {
                buffer: &buffer,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: None,
                },
            },
            image.size(),
        );
        Self {
            buffer,
            width: width as usize,
            stride: stride as usize,
        }
    }

    pub(super) fn read(self, device: &Device) -> Result<Vec<u8>, String> {
        let (tx, rx) = mpsc::channel();
        let slice = self.buffer.slice(..);
        slice.map_async(MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
        device
            .poll(PollType::wait_indefinitely())
            .map_err(|e| e.to_string())?;
        rx.recv()
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        let rows = slice.get_mapped_range();
        let mut bytes = Vec::with_capacity(rows.len() / self.stride * self.width);
        for row in rows.chunks_exact(self.stride) {
            bytes.extend_from_slice(&row[..self.width]);
        }
        drop(rows);
        self.buffer.unmap();
        Ok(bytes)
    }
}
