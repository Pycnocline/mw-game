//! 剔除用的缓冲：命令副本、两份间接参数、逐槽位可见标记和深度金字塔。
use mw_graphics::voxel::cull::{CullFrame, DrawIndexedIndirectArgs};
use wgpu::*;

/// 动态偏移的步长，金字塔每一层占一段。
pub const LEVEL_STRIDE: u32 = 256;
/// 金字塔最多层数，够 65536 像素宽。
const MAX_LEVELS: u64 = 16;

/// 测试着色器的全局量，布局与 `cull.wgsl` 一致。
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Params {
    eye_proj: [f32; 16],
    eye: [f32; 4],
    size: [f32; 2],
    count: u32,
    levels: u32,
    overhang: f32,
    pad: [f32; 3],
}

impl Params {
    pub fn new(frame: &CullFrame<'_>, size: [u32; 2], levels: u32, overhang: f32) -> Self {
        Self {
            eye_proj: frame.eye_proj.to_cols_array(),
            eye: frame.eye.extend(0.).to_array(),
            size: size.map(|v| v as f32),
            count: frame.commands.len() as u32,
            levels,
            overhang,
            pad: [0.; 3],
        }
    }
}

/// 金字塔一层：在大缓冲里的起点和尺寸，布局与 `pyramid.wgsl` 一致。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Level {
    pub offset: u32,
    pub source: u32,
    pub size: [u32; 2],
    pub source_size: [u32; 2],
    pad: [u32; 2],
}

/// 第 0 层是画面的一半，逐层减半（向上取整）直到 1×1。
pub fn layout(screen: [u32; 2]) -> Vec<Level> {
    let mut out: Vec<Level> = Vec::new();
    let mut from = screen;
    let (mut offset, mut source) = (0, 0);
    loop {
        let size = from.map(|v| v.div_ceil(2).max(1));
        out.push(Level {
            offset,
            source,
            size,
            source_size: from,
            pad: [0; 2],
        });
        if size == [1, 1] {
            return out;
        }
        source = offset;
        offset += size[0] * size[1];
        from = size;
    }
}

fn buffer(device: &Device, label: &str, size: u64, usage: BufferUsages) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: Some(label),
        size,
        usage,
        mapped_at_creation: false,
    })
}

fn commands_bytes(count: u64) -> u64 {
    count * std::mem::size_of::<DrawIndexedIndirectArgs>() as u64
}

pub struct Buffers {
    pub commands: Buffer,
    pub first: Buffer,
    pub second: Buffer,
    /// 按槽位号记上一帧看不看得见。扩容后清零，等于全部按新露出处理。
    pub visible: Buffer,
    pub pyramid: Buffer,
    pub level_info: Buffer,
    pub params: Buffer,
    capacity: u64,
    slots: u64,
    count: u32,
    revision: Option<u64>,
    screen: [u32; 2],
    levels: Vec<Level>,
}

impl Buffers {
    pub fn new(device: &Device) -> Self {
        let [commands, first, second] = Self::command_buffers(device, 1024);
        Self {
            commands,
            first,
            second,
            visible: Self::visible_buffer(device, 4096),
            pyramid: Self::pyramid_buffer(device, 1),
            level_info: buffer(
                device,
                "occlusion levels",
                u64::from(LEVEL_STRIDE) * MAX_LEVELS,
                BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            ),
            params: buffer(
                device,
                "occlusion params",
                std::mem::size_of::<Params>() as u64,
                BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            ),
            capacity: 1024,
            slots: 4096,
            count: 0,
            revision: None,
            screen: [0, 0],
            levels: Vec::new(),
        }
    }

    fn command_buffers(device: &Device, count: u64) -> [Buffer; 3] {
        let out = BufferUsages::STORAGE | BufferUsages::INDIRECT | BufferUsages::COPY_SRC;
        let size = commands_bytes(count);
        [
            buffer(
                device,
                "occlusion commands",
                size,
                BufferUsages::STORAGE | BufferUsages::COPY_DST,
            ),
            buffer(device, "occlusion first", size, out),
            buffer(device, "occlusion second", size, out),
        ]
    }

    fn visible_buffer(device: &Device, slots: u64) -> Buffer {
        buffer(
            device,
            "occlusion visible",
            slots * 4,
            BufferUsages::STORAGE,
        )
    }

    fn pyramid_buffer(device: &Device, texels: u64) -> Buffer {
        buffer(
            device,
            "occlusion pyramid",
            texels * 4,
            BufferUsages::STORAGE,
        )
    }

    pub fn count(&self) -> u32 {
        self.count
    }

    pub fn levels(&self) -> &[Level] {
        &self.levels
    }

    /// 命令变了才重传；条数或槽位超出容量时换大缓冲。
    pub fn upload(&mut self, device: &Device, queue: &Queue, frame: &CullFrame<'_>) {
        if self.revision == Some(frame.revision) {
            return;
        }
        self.revision = Some(frame.revision);
        let count = frame.commands.len() as u64;
        self.count = count as u32;
        if count > self.capacity {
            self.capacity = count.next_power_of_two();
            [self.commands, self.first, self.second] = Self::command_buffers(device, self.capacity);
        }
        let slots = frame
            .commands
            .iter()
            .map(|c| u64::from(c.first_instance) + 1)
            .max()
            .unwrap_or(0);
        if slots > self.slots {
            self.slots = slots.next_power_of_two();
            self.visible = Self::visible_buffer(device, self.slots);
        }
        queue.write_buffer(&self.commands, 0, bytemuck::cast_slice(frame.commands));
        // 第一遍只用到条数，测试用的全局量在第二遍整份重写。
        let params = Params::new(frame, self.screen, self.levels.len() as u32, 0.);
        queue.write_buffer(&self.params, 0, bytemuck::bytes_of(&params));
    }

    pub fn fit_pyramid(&mut self, device: &Device, queue: &Queue, screen: [u32; 2]) {
        if self.screen == screen {
            return;
        }
        self.screen = screen;
        self.levels = layout(screen);
        let last = self.levels[self.levels.len() - 1];
        let texels = u64::from(last.offset) + 1;
        self.pyramid = Self::pyramid_buffer(device, texels);
        for (i, level) in self.levels.iter().enumerate() {
            let at = i as u64 * u64::from(LEVEL_STRIDE);
            queue.write_buffer(&self.level_info, at, bytemuck::bytes_of(level));
        }
    }
}
