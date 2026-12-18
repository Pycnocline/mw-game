//! 声卡后端：把 `mw-audio` 的播放指令交给 rodio 出声。
//!
//! 这是 [`mw_audio::Backend`] 的一个实现，规则层完全不知道 rodio 的存在；以后换自研混音，
//! 只要另写一个实现 `Backend` 的类型。没有声卡或打不开设备时 [`Speaker::open`] 返回错误，
//! 调用方退回不出声的后端，游戏照常运行。
//!
//! 音效文件从资源包的 `sounds/` 读（16 位 PCM WAV），读不到就用 `mw_audio::synth` 合成的占位音。
//! 目前不做方位：位置信息先忽略，只有音量和音高。

use mw_audio::{synth, Backend, Play};
use rodio::{buffer::SamplesBuffer, OutputStream, OutputStreamBuilder, Source};
use std::{collections::HashMap, path::PathBuf, rc::Rc};

pub struct Speaker {
    stream: OutputStream,
    /// 资源包目录，音效文件在它下面的 `sounds/`。
    pack: Option<PathBuf>,
    clips: HashMap<String, Rc<synth::Clip>>,
}

impl Speaker {
    /// 打开默认输出设备。
    pub fn open(pack: Option<PathBuf>) -> Result<Self, String> {
        let mut stream =
            OutputStreamBuilder::open_default_stream().map_err(|e| format!("打不开声卡：{e}"))?;
        stream.log_on_drop(false);
        Ok(Self {
            stream,
            pack,
            clips: HashMap::new(),
        })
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
}
