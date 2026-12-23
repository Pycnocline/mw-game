//! 时域放大的统一接口。每种算法是一个实现，换算法不影响场景、运动通道和界面。
#[cfg(not(target_os = "macos"))]
use std::sync::Arc;
use std::sync::Mutex;
use wgpu::*;

mod ai;
#[cfg(test)]
mod bench;
mod dilate;
mod own;
pub mod shared;

#[cfg(test)]
pub(crate) fn shader_sources() -> Vec<(String, String)> {
    let mut sources = own::shader_sources();
    sources.extend(ai::sources());
    sources
}
#[cfg(target_os = "macos")]
pub(crate) mod system;
#[cfg(not(target_os = "macos"))]
mod xess;

pub use shared::Shared;

/// 一帧的输入。颜色在显示空间或线性亮度（创建时选定），深度近处为 0，运动以整幅画面的宽高为单位、指向上一帧、不含抖动。
pub struct Inputs<'a> {
    pub color: &'a Texture,
    /// 1×1 的曝光值，颜色是线性亮度时给出。
    pub exposure: Option<&'a Texture>,
    pub depth: &'a Texture,
    pub motion: &'a Texture,
    pub reactive: &'a Texture,
    pub result: &'a Texture,
    /// 本帧抖动后的裁剪坐标（深度先减一）到上一帧裁剪坐标，只对静止的世界成立。
    pub reprojection: [f32; 16],
    /// 子像素偏移，单位绘制像素。
    pub jitter: [f32; 2],
    pub near: f32,
    pub far: f32,
    /// 垂直视野，弧度。
    pub fovy: f32,
    /// 距上一帧的毫秒数。
    pub delta_ms: f32,
    /// 锐化强度，0 为不锐化。
    pub sharpness: f32,
    /// 丢掉历史，从这一帧重新累积。
    pub reset: bool,
    /// 相机的位置或朝向改变。子像素抖动和物体动画不算相机移动。
    pub moving: bool,
}

/// 放大时顺带算好的中间结果，供插帧这类功能使用，只读。两张贴图都是绘制尺寸、单采样，
/// 只在下一次录制之前有效。
#[derive(Clone, Copy)]
pub struct Guides<'a> {
    /// `Rgba16Float`。xy 是按近处物体扩张后的运动：以整幅画面的宽高为单位、指向上一帧、不含抖动；
    /// z 的绝对值是上一帧同一处的可信度，1 为同一个表面，0 为刚露出来或在画面外，负号表示在深度轮廓上；
    /// w 是反应遮罩，越大越不能沿用旧画面（水面、玻璃、雨丝）。
    pub prepared: &'a TextureView,
    /// `R32Float`，上一帧沿视线方向的距离，单位格；天空是远裁剪面的两倍。
    pub past: &'a TextureView,
    pub render: [u32; 2],
}

/// 时域放大算法。实现独占自己的历史贴图。
pub trait Upscaler: Send {
    /// 按绘制尺寸和窗口尺寸准备贴图，历史随之清空。
    fn resize(&mut self, queue: &Queue, render: [u32; 2], display: [u32; 2]);

    /// 记录放大命令，结果写进 `result`。出错时不得已记录半截命令。
    ///
    /// 有的算法只能写进自己的命令缓冲，这时把它返回；调用方须把它排在 `encoder`
    /// 已录内容之后、后续内容之前提交。
    fn record(
        &mut self,
        encoder: &mut CommandEncoder,
        inputs: &Inputs<'_>,
    ) -> Result<Option<CommandBuffer>, String>;

    /// 这一帧算好的运动与上一帧深度，录完 [`Self::record`] 后取。
    /// 算法不提供，或这一帧丢掉了历史时为 `None`。
    fn guides(&self) -> Option<Guides<'_>> {
        None
    }
}

/// 玩家选的放大算法。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Method {
    /// 各家显卡通用的，或系统自带的；用不了时自动改用自研的。
    #[default]
    General,
    /// 自研的，按方块世界定制，任何后端都能用。
    Own,
    /// 厂商的 XeSS-SR；用不了时自动改用通用的。
    XessSr,
    /// 实验性的两倍时域重建，使用本作画面训练的内置参数。
    Ai,
}

/// 编译线程与渲染线程不能同时直接用图形队列时，靠它错开。
static QUEUE: Mutex<()> = Mutex::new(());

/// 这台设备能用哪些算法，创建设备时就定下了。
#[derive(Clone)]
pub struct Source {
    pub backend: Backend,
    #[cfg(not(target_os = "macos"))]
    xess: Option<Arc<xess::Library>>,
    /// 想用厂商算法却没能准备好的原因。
    pub refused: Option<String>,
}

impl Source {
    pub fn general(backend: Backend) -> Self {
        Self {
            backend,
            #[cfg(not(target_os = "macos"))]
            xess: None,
            refused: None,
        }
    }

    /// 设备是否已按厂商算法的要求创建。
    #[cfg(not(target_os = "macos"))]
    fn vendor(&self) -> Option<&Arc<xess::Library>> {
        self.xess.as_ref()
    }

    #[cfg(target_os = "macos")]
    fn vendor(&self) -> Option<&std::convert::Infallible> {
        None
    }

    /// 实际会用的算法。
    fn method(&self, device: &Device, wanted: Method) -> Method {
        match (wanted, self.vendor()) {
            (Method::XessSr, Some(_)) => Method::XessSr,
            (Method::Own, _) => Method::Own,
            (Method::Ai, _) => Method::Ai,
            _ if self.general_missing(device).is_some() => Method::Own,
            _ => Method::General,
        }
    }

    /// 通用算法缺什么；`None` 表示可用。
    pub fn general_missing(&self, device: &Device) -> Option<&'static str> {
        #[cfg(target_os = "macos")]
        if self.backend == Backend::Metal {
            return system::System::missing(device);
        }
        Shared::missing(device, self.backend)
    }
}

/// 游戏旁边有没有厂商算法的库文件。
pub fn xess_installed() -> bool {
    #[cfg(not(target_os = "macos"))]
    return xess::installed();
    #[cfg(target_os = "macos")]
    false
}

/// 创建图形设备。选了厂商算法就按它的要求创建；不行则照常创建，并留下原因。
pub fn open_device(
    adapter: &Adapter,
    desc: &DeviceDescriptor<'_>,
    method: Method,
) -> Result<(Device, Queue, Source), RequestDeviceError> {
    let mut source = Source::general(adapter.get_info().backend);
    #[cfg(not(target_os = "macos"))]
    if method == Method::XessSr {
        let tried = xess::Library::load()
            .and_then(|library| Ok((xess::open(adapter, desc, &library)?, library)));
        match tried {
            Ok(((device, queue), library)) => {
                source.xess = Some(Arc::new(library));
                return Ok((device, queue, source));
            }
            Err(why) => source.refused = Some(why),
        }
    }
    #[cfg(target_os = "macos")]
    if method == Method::XessSr {
        source.refused = Some("这个系统没有 XeSS-SR".into());
    }
    if let Some(why) = &source.refused {
        eprintln!("改用通用超分：{why}");
    }
    let (device, queue) = pollster::block_on(adapter.request_device(desc))?;
    Ok((device, queue, source))
}

/// 这台设备为什么用不了时域放大；`None` 表示有算法可用。
pub fn missing(device: &Device, source: &Source, method: Method) -> Option<&'static str> {
    match source.method(device, method) {
        Method::Ai | Method::Own => own::Own::missing(source.backend),
        Method::General | Method::XessSr => None,
    }
}

/// 选一种算法并备好，连同实际选中的一起返回。先用 [`missing`] 确认可用。
/// `linear` 表示输入是线性亮度，建好后不能改。
pub fn create(
    device: &Device,
    queue: &Queue,
    source: &Source,
    method: Method,
    linear: bool,
) -> Result<(Box<dyn Upscaler>, Method), String> {
    let method = source.method(device, method);
    #[cfg(not(target_os = "macos"))]
    if let (Method::XessSr, Some(library)) = (method, source.vendor()) {
        let made = xess::Xess::new(device, library.clone(), linear);
        return Ok((Box::new(made), Method::XessSr));
    }
    if method == Method::Ai {
        return Ok((Box::new(ai::Ai::new(device, queue, linear)?), Method::Ai));
    }
    if method == Method::Own {
        return Ok((Box::new(own::Own::new(device, queue, linear)?), Method::Own));
    }
    #[cfg(target_os = "macos")]
    if source.backend == Backend::Metal {
        return match system::System::new(device, linear) {
            Ok(made) => Ok((Box::new(made), Method::General)),
            Err(why) => {
                eprintln!("改用自研超分：{why}");
                Ok((Box::new(own::Own::new(device, queue, linear)?), Method::Own))
            }
        };
    }
    debug_assert_eq!(source.backend, Backend::Vulkan);
    let _queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
    match Shared::new(device, queue, linear) {
        Ok(made) => Ok((Box::new(made), Method::General)),
        Err(why) => {
            eprintln!("改用自研超分：{why}");
            Ok((Box::new(own::Own::new(device, queue, linear)?), Method::Own))
        }
    }
}
