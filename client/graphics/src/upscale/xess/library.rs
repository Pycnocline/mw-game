//! 厂商动态库的载入与函数表。结构和常量与 SDK 的 `xess.h`、`xess_vk.h` 逐项对应。
//!
//! 库文件不在仓库里，也不在链接时依赖。它放在游戏程序旁边，没有就当作不可用。
use ash::vk;
use std::ffi::{c_char, c_void, CStr};
use std::path::{Path, PathBuf};

pub type Context = *mut c_void;
/// 0 为成功，负数为错误，正数为警告。
pub type Code = i32;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Size {
    pub x: u32,
    pub y: u32,
}

impl From<[u32; 2]> for Size {
    fn from([x, y]: [u32; 2]) -> Self {
        Self { x, y }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Picture {
    pub view: vk::ImageView,
    pub image: vk::Image,
    pub range: vk::ImageSubresourceRange,
    pub format: vk::Format,
    pub width: u32,
    pub height: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Init {
    pub output: Size,
    pub preset: i32,
    pub flags: u32,
    pub creation_node_mask: u32,
    pub visible_node_mask: u32,
    pub buffer_heap: vk::DeviceMemory,
    pub buffer_offset: u64,
    pub texture_heap: vk::DeviceMemory,
    pub texture_offset: u64,
    pub cache: vk::PipelineCache,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Execute {
    pub color: Picture,
    pub velocity: Picture,
    pub depth: Picture,
    pub exposure: Picture,
    pub responsive: Picture,
    pub output: Picture,
    pub jitter: [f32; 2],
    pub exposure_scale: f32,
    pub reset: u32,
    pub input: Size,
    /// 颜色、运动、深度、遮罩、保留、输出的起点，都从左上角开始。
    pub bases: [Size; 6],
}

/// 输入颜色在显示空间，不再做色调映射。
pub const LDR: u32 = 1 << 6;
/// 提供反应遮罩。
pub const RESPONSIVE: u32 = 1 << 3;
/// 质量预设，从原生抗锯齿到放大三倍；放大越多越靠后。
pub const PRESETS: [i32; 7] = [106, 105, 104, 103, 102, 101, 100];

type Names = *const *const c_char;

/// 用到的函数。测试用替身填同一张表。
#[derive(Clone, Copy)]
pub struct Api {
    pub instance_extensions: unsafe extern "C" fn(*mut u32, *mut Names, *mut u32) -> Code,
    pub device_extensions:
        unsafe extern "C" fn(vk::Instance, vk::PhysicalDevice, *mut u32, *mut Names) -> Code,
    pub device_features:
        unsafe extern "C" fn(vk::Instance, vk::PhysicalDevice, *mut *mut c_void) -> Code,
    pub create:
        unsafe extern "C" fn(vk::Instance, vk::PhysicalDevice, vk::Device, *mut Context) -> Code,
    pub destroy: unsafe extern "C" fn(Context) -> Code,
    pub input_range:
        unsafe extern "C" fn(Context, *const Size, i32, *mut Size, *mut Size, *mut Size) -> Code,
    pub velocity_scale: unsafe extern "C" fn(Context, f32, f32) -> Code,
    pub init: unsafe extern "C" fn(Context, *const Init) -> Code,
    pub execute: unsafe extern "C" fn(Context, vk::CommandBuffer, *const Execute) -> Code,
}

/// 载入后的库。函数表的有效期由它保证。
pub struct Library {
    pub api: Api,
    _file: Option<libloading::Library>,
}

/// 库文件该放的位置；这个系统没有官方版本时为 `None`。
fn location() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    Some(std::env::current_exe().ok()?.with_file_name("libxess.dll"))
}

/// 游戏旁边有没有库文件。
pub fn installed() -> bool {
    location().is_some_and(|p| p.is_file())
}

impl Library {
    /// 从游戏旁边载入。只认绝对路径，不搜索别的目录。
    pub fn load() -> Result<Self, String> {
        let path = location().ok_or("这个系统没有 XeSS-SR 的库")?;
        Self::open(&path)
    }

    pub fn open(path: &Path) -> Result<Self, String> {
        let fail = |e: libloading::Error| format!("无法载入 {}：{e}", path.display());
        // SAFETY: 载入的是玩家放在游戏旁边的厂商库；各函数的签名与 SDK 头文件一致。
        unsafe {
            let file = libloading::Library::new(path).map_err(fail)?;
            macro_rules! find {
                ($name:literal) => {
                    *file.get(concat!($name, "\0").as_bytes()).map_err(fail)?
                };
            }
            let api = Api {
                instance_extensions: find!("xessVKGetRequiredInstanceExtensions"),
                device_extensions: find!("xessVKGetRequiredDeviceExtensions"),
                device_features: find!("xessVKGetRequiredDeviceFeatures"),
                create: find!("xessVKCreateContext"),
                destroy: find!("xessDestroyContext"),
                input_range: find!("xessGetOptimalInputResolution"),
                velocity_scale: find!("xessSetVelocityScale"),
                init: find!("xessVKInit"),
                execute: find!("xessVKExecute"),
            };
            Ok(Self {
                api,
                _file: Some(file),
            })
        }
    }

    #[cfg(test)]
    pub fn fake(api: Api) -> Self {
        Self { api, _file: None }
    }
}

/// 把返回码变成结果；警告不算失败。
pub fn check(step: &str, code: Code) -> Result<(), String> {
    let why = match code {
        0.. => return Ok(()),
        -1 => "显卡不支持",
        -2 => "显卡驱动不支持",
        -5 => "显存不够",
        _ => "内部错误",
    };
    Err(format!("XeSS-SR {step}失败：{why}（{code}）"))
}

/// 复制库返回的名字列表。
///
/// # Safety
/// `names` 须指向 `count` 个以零结尾的字符串。
pub unsafe fn copy_names(count: u32, names: Names) -> Vec<&'static CStr> {
    (0..count as usize)
        .map(|i| {
            // 设备会一直留着这些名字，库却可能先卸载；只有寥寥几个，留到进程结束。
            let owned = unsafe { CStr::from_ptr(*names.add(i)) }.to_owned();
            &*Box::leak(owned.into_boxed_c_str())
        })
        .collect()
}
