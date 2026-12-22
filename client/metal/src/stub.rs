//! 非 macOS 平台的占位后端实现，保证全工作区跨平台编译通过。
use std::path::Path;

use mw_scene::scene::Frame;
use raw_window_handle::HasWindowHandle;

use crate::types::{FrameStats, MetalReport, UpscaleMode, VoxelVertex};

const UNSUPPORTED: &str = "原生 Metal 后端仅支持 macOS";

/// 非 macOS 平台上的空后端（不可构造，`window`/`offscreen` 恒返回错误）。
pub(crate) enum Backend {}

impl Backend {
    pub(crate) fn window<W: HasWindowHandle>(
        _handle: &W,
        _size: [u32; 2],
        _vsync: bool,
        _archive_path: Option<&Path>,
    ) -> Result<Self, String> {
        Err(UNSUPPORTED.into())
    }

    pub(crate) fn offscreen(_size: [u32; 2], _archive_path: Option<&Path>) -> Result<Self, String> {
        Err(UNSUPPORTED.into())
    }

    pub(crate) fn resize(&mut self, _size: [u32; 2]) {
        match *self {}
    }

    pub(crate) fn set_vsync(&mut self, _on: bool) {
        match *self {}
    }

    pub(crate) fn set_upscale(&mut self, _scale: f32, _mode: UpscaleMode) {
        match *self {}
    }

    pub(crate) fn set_frame_interpolation(&mut self, _on: bool) -> Result<(), String> {
        match *self {}
    }

    pub(crate) fn set_time_of_day(&mut self, _t: f32) {
        match *self {}
    }

    pub(crate) fn upload_chunk(
        &mut self,
        _key: [i32; 3],
        _revision: u64,
        _vertices: &[VoxelVertex],
        _indices: &[u32],
    ) -> bool {
        match *self {}
    }

    pub(crate) fn remove_chunk(&mut self, _key: [i32; 3]) -> bool {
        match *self {}
    }

    pub(crate) fn draw(
        &mut self,
        _frame: &Frame<'_>,
        _ctx: &egui::Context,
        _out: egui::FullOutput,
        _snapshot: Option<&Path>,
    ) -> Result<FrameStats, String> {
        match *self {}
    }

    pub(crate) fn report(&self) -> &MetalReport {
        match *self {}
    }

    pub(crate) fn wait_idle(&self) {
        match *self {}
    }

    pub(crate) fn size(&self) -> [u32; 2] {
        match *self {}
    }

    pub(crate) fn render_size(&self) -> [u32; 2] {
        match *self {}
    }

    pub(crate) fn upscale_mode(&self) -> UpscaleMode {
        match *self {}
    }

    pub(crate) fn frame_interpolation(&self) -> bool {
        match *self {}
    }

    pub(crate) fn chunk_count(&self) -> usize {
        match *self {}
    }

    pub(crate) fn save_pipeline_archive(&self, _path: &Path) -> Result<(), String> {
        match *self {}
    }

    pub(crate) fn read_interpolated_rgba(&self) -> Result<Option<(u32, u32, Vec<u8>)>, String> {
        match *self {}
    }
}
