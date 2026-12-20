//! Screenshots.
//!
//! A window screenshot never renders the frame again: once the frame is drawn
//! into the surface texture, the same command encoder copies it into a
//! read-back buffer. The buffer is mapped without waiting, polled a frame or
//! two later, and a background thread turns the rows into RGBA and writes the
//! PNG, so the main thread neither stalls nor flashes. Failures come back as
//! messages from [`Shots::poll`]; nothing here panics or aborts a frame.
//!
//! The copy keeps the surface format. Windows surfaces are usually BGRA, which
//! the writer swaps; rows are padded to 256 bytes in the buffer and are
//! trimmed again.

use std::{
    fs::File,
    io::BufWriter,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
};
use wgpu::*;

/// Target texture of the offscreen snapshot path, in the format the pipelines
/// were built for. A different format makes the render pass invalid.
pub fn texture(device: &Device, size: [u32; 2], format: TextureFormat) -> Texture {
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
        format,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

/// Whether the pixel bytes of `format` come blue first.
pub fn is_bgra(format: TextureFormat) -> bool {
    matches!(
        format,
        TextureFormat::Bgra8Unorm | TextureFormat::Bgra8UnormSrgb
    )
}

/// Bytes per row in the read-back buffer for an image `width` pixels wide.
pub fn padded_row(width: u32) -> u32 {
    (4 * width).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT)
}

/// Pads of the buffer rows removed and the channels put in RGBA order.
pub fn rgba_rows(data: &[u8], width: u32, height: u32, bgra: bool) -> Vec<u8> {
    let (row, pitch) = (4 * width as usize, padded_row(width) as usize);
    let mut out = Vec::with_capacity(row * height as usize);
    for line in data.chunks_exact(pitch).take(height as usize) {
        out.extend_from_slice(&line[..row]);
    }
    if bgra {
        for px in out.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
    }
    out
}

/// Writes an RGBA image as a PNG file.
pub fn write_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    let file = File::create(path).map_err(|e| format!("{}：{e}", path.display()))?;
    let mut png = png::Encoder::new(BufWriter::new(file), width, height);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header()
        .and_then(|mut out| out.write_image_data(rgba))
        .map_err(|e| e.to_string())
}

/// A copy of one frame on its way to a file.
pub struct Readback {
    buffer: Buffer,
    width: u32,
    height: u32,
    bgra: bool,
}

impl Readback {
    /// Records the copy of `image` into `encoder`. Call before the encoder is
    /// submitted; the texture needs the `COPY_SRC` usage.
    pub fn record(device: &Device, encoder: &mut CommandEncoder, image: &Texture) -> Self {
        let (width, height) = (image.width(), image.height());
        let buffer = device.create_buffer(&BufferDescriptor {
            label: Some("screenshot"),
            size: u64::from(height) * u64::from(padded_row(width)),
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            image.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &buffer,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row(width)),
                    rows_per_image: None,
                },
            },
            image.size(),
        );
        Self {
            buffer,
            width,
            height,
            bgra: is_bgra(image.format()),
        }
    }

    /// Reads the mapped rows and writes the file. Runs on a worker thread.
    fn finish(self, path: &Path) -> Result<(), String> {
        let rgba = {
            let view = self.buffer.slice(..).get_mapped_range();
            rgba_rows(&view, self.width, self.height, self.bgra)
        };
        self.buffer.unmap();
        write_png(path, self.width, self.height, &rgba)
    }

    /// Reads the copy back and writes the file, waiting for the GPU. For the
    /// offscreen tools, which have nothing else to do meanwhile.
    pub fn save_now(self, device: &Device, path: &Path) -> Result<(), String> {
        let slice = self.buffer.slice(..);
        let (tx, rx) = mpsc::channel();
        slice.map_async(MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        device
            .poll(PollType::wait_indefinitely())
            .map_err(|e| e.to_string())?;
        rx.recv()
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        self.finish(path)
    }
}

struct Waiting {
    readback: Readback,
    path: PathBuf,
    mapped: mpsc::Receiver<Result<(), BufferAsyncError>>,
}

/// Screenshots that are mapped or being written, and their outcome.
pub struct Shots {
    waiting: Vec<Waiting>,
    sender: mpsc::Sender<(PathBuf, Result<(), String>)>,
    done: mpsc::Receiver<(PathBuf, Result<(), String>)>,
}

impl Default for Shots {
    fn default() -> Self {
        let (sender, done) = mpsc::channel();
        Self {
            waiting: Vec::new(),
            sender,
            done,
        }
    }
}

impl Shots {
    /// Starts mapping a recorded copy. Call after the encoder holding it was
    /// submitted. Returns at once.
    pub fn start(&mut self, readback: Readback, path: PathBuf) {
        let (tx, mapped) = mpsc::channel();
        readback
            .buffer
            .slice(..)
            .map_async(MapMode::Read, move |r| {
                let _ = tx.send(r);
            });
        self.waiting.push(Waiting {
            readback,
            path,
            mapped,
        });
    }

    /// Hands the copies the GPU has finished to a worker thread each and
    /// returns the files written or failed since the last call. Never waits.
    pub fn poll(&mut self, device: &Device) -> Vec<(PathBuf, Result<(), String>)> {
        if !self.waiting.is_empty() {
            let _ = device.poll(PollType::Poll);
        }
        let mut still = Vec::new();
        for w in self.waiting.drain(..) {
            match w.mapped.try_recv() {
                Ok(Ok(())) => {
                    let sender = self.sender.clone();
                    thread::spawn(move || {
                        let result = w.readback.finish(&w.path);
                        let _ = sender.send((w.path, result));
                    });
                }
                Ok(Err(e)) => {
                    let _ = self.sender.send((w.path, Err(e.to_string())));
                }
                Err(mpsc::TryRecvError::Empty) => still.push(w),
                Err(mpsc::TryRecvError::Disconnected) => {
                    let _ = self.sender.send((w.path, Err("读回被取消".into())));
                }
            }
        }
        self.waiting = still;
        self.done.try_iter().collect()
    }

    /// Copies the frame just drawn for a screenshot: `offscreen` is the tool's own
    /// texture (written out at once), `window` the presented surface texture
    /// (written in the background).
    pub fn record(
        device: &Device,
        encoder: &mut CommandEncoder,
        offscreen: Option<&Texture>,
        window: Option<&Texture>,
    ) -> Option<Readback> {
        offscreen
            .or(window)
            .map(|image| Readback::record(device, encoder, image))
    }

    /// Hands over the copy once its encoder is submitted.
    pub fn submitted(
        &mut self,
        device: &Device,
        readback: Readback,
        path: &Path,
        offscreen: bool,
    ) -> Result<(), String> {
        if offscreen {
            return readback.save_now(device, path);
        }
        self.start(readback, path.to_path_buf());
        Ok(())
    }

    /// Whether this window frame is copied out for `file`. A surface that cannot
    /// be copied reports the failure and leaves the frame alone.
    pub fn window_copy(&self, file: Option<&Path>, window: bool, can_copy: bool) -> bool {
        let Some(path) = file.filter(|_| window) else {
            return false;
        };
        if !can_copy {
            let reason = "这块显卡的窗口不支持截图".to_string();
            let _ = self.sender.send((path.to_path_buf(), Err(reason)));
        }
        can_copy
    }
}

#[cfg(test)]
mod tests;
