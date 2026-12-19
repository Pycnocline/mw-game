//! 声卡后端：把 `mw-audio` 的播放指令交给 rodio 出声。
//!
//! 这是 [`mw_audio::Backend`] 的一个实现，规则层完全不知道 rodio 的存在；以后换自研混音，
//! 只要另写一个实现 `Backend` 的类型。没有声卡或打不开设备时 [`Speaker::open`] 返回错误，
//! 也可使用 [`FallbackSpeaker`] 在运行时热回退到无声模式并向宿主提供提示。
//!
//! 音效文件从资源包的 `sounds/` 读（16 位 PCM WAV），读不到就用 `mw_audio::synth` 合成的占位音。
//! 目前不做方位：位置信息先忽略，只有音量和音高。
#![forbid(unsafe_code)]

mod fallback;

pub use fallback::FallbackSpeaker;

use mw_audio::{synth, Backend, Play};
use rodio::{
    buffer::SamplesBuffer,
    cpal::{
        self,
        traits::{DeviceTrait, HostTrait},
    },
    OutputStream, OutputStreamBuilder, Source, StreamError,
};
use std::{
    collections::HashMap,
    path::PathBuf,
    rc::Rc,
    sync::{Arc, Mutex},
};

/// 枚举当前主机可用的音频输出设备名称。枚举失败时返回空列表。
pub fn list_output_devices() -> Vec<String> {
    let Ok(devices) = cpal::default_host().output_devices() else {
        return Vec::new();
    };
    devices.filter_map(|d| d.name().ok()).collect()
}

/// 打开指定配置构建器并挂载错误回调，用于检测运行时设备断开。
fn open_with_err(
    builder: OutputStreamBuilder,
    stream_error: &Arc<Mutex<Option<String>>>,
) -> Result<OutputStream, StreamError> {
    let err_cb = Arc::clone(stream_error);
    let mut stream = builder
        .with_error_callback(move |e| {
            if let Ok(mut slot) = err_cb.lock() {
                *slot = Some(e.to_string());
            }
        })
        .open_stream_or_fallback()?;
    stream.log_on_drop(false);
    Ok(stream)
}

/// 打开默认输出设备；默认设备不可用时顺次尝试其余输出设备。
fn open_default(stream_error: &Arc<Mutex<Option<String>>>) -> Result<OutputStream, String> {
    let first_err = match OutputStreamBuilder::from_default_device()
        .and_then(|b| open_with_err(b, stream_error))
    {
        Ok(stream) => return Ok(stream),
        Err(e) => e,
    };
    if let Ok(devices) = cpal::default_host().output_devices() {
        for dev in devices {
            if let Ok(stream) =
                OutputStreamBuilder::from_device(dev).and_then(|b| open_with_err(b, stream_error))
            {
                return Ok(stream);
            }
        }
    }
    Err(format!("打不开声卡：{first_err}"))
}

/// 按名称查找并打开指定输出设备。
fn open_by_name(
    target: &str,
    stream_error: &Arc<Mutex<Option<String>>>,
) -> Result<OutputStream, String> {
    let mut devices = cpal::default_host()
        .output_devices()
        .map_err(|e| format!("枚举输出设备失败：{e}"))?;
    let dev = devices
        .find(|d| d.name().ok().as_deref() == Some(target))
        .ok_or_else(|| format!("找不到输出设备：{target}"))?;
    OutputStreamBuilder::from_device(dev)
        .and_then(|b| open_with_err(b, stream_error))
        .map_err(|e| format!("打不开输出设备 {target}：{e}"))
}

/// 绑定到单个 rodio 输出流的音频后端。
pub struct Speaker {
    stream: OutputStream,
    stream_error: Arc<Mutex<Option<String>>>,
    /// 资源包目录，音效文件在它下面的 `sounds/`。
    pack: Option<PathBuf>,
    clips: HashMap<String, Rc<synth::Clip>>,
}

impl Speaker {
    /// 打开默认输出设备。
    pub fn open(pack: Option<PathBuf>) -> Result<Self, String> {
        Self::open_named(None, pack)
    }

    /// 打开指定名称的输出设备；`device` 为 `None` 时打开默认设备。
    pub fn open_named(device: Option<&str>, pack: Option<PathBuf>) -> Result<Self, String> {
        let stream_error = Arc::new(Mutex::new(None));
        let stream = match device {
            None => open_default(&stream_error)?,
            Some(name) => open_by_name(name, &stream_error)?,
        };
        Ok(Self {
            stream,
            stream_error,
            pack,
            clips: HashMap::new(),
        })
    }

    /// 取出最近一次异步流错误（若有），供热回退后端判断是否已断线。
    pub fn take_stream_error(&self) -> Option<String> {
        self.stream_error.lock().ok().and_then(|mut s| s.take())
    }

    /// 取一段音频：资源包里的文件优先，缺了或坏了就合成占位音。结果按名字缓存。
    fn clip(&mut self, play: &Play) -> Rc<synth::Clip> {
        let name = play.file.clone().unwrap_or_else(|| play.key.clone());
        if let Some(c) = self.clips.get(&name) {
            return c.clone();
        }
        let loaded = play.file.as_ref().and_then(|f| {
            let path = self.pack.as_ref()?.join("sounds").join(f);
            let bytes = std::fs::read(&path).ok()?;
            match synth::Clip::from_wav(&bytes) {
                Ok(c) => Some(c),
                Err(e) => {
                    eprintln!("音效 {} 读不了：{e}", path.display());
                    None
                }
            }
        });
        let clip = Rc::new(loaded.unwrap_or_else(|| synth::placeholder(&play.key)));
        self.clips.insert(name, clip.clone());
        clip
    }
}

impl Backend for Speaker {
    fn play(&mut self, play: &Play) {
        let clip = self.clip(play);
        let source = SamplesBuffer::new(1, clip.rate, clip.samples.clone())
            .amplify(play.volume)
            .speed(play.pitch);
        self.stream.mixer().add(source);
    }

    fn take_notice(&mut self) -> Option<String> {
        self.take_stream_error()
    }
}
