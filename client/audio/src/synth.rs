//! 占位音：资源包没有对应文件时现场合成。确定性：同一个音效名永远合成同一段。

/// 一段单声道音频，浮点采样，-1..=1。
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub rate: u32,
    pub samples: Vec<f32>,
}

pub const RATE: u32 = 22_050;

struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

fn seed_of(key: &str) -> u32 {
    key.bytes().fold(2_166_136_261u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(16_777_619)
    }) | 1
}

/// 由音效名合成占位音：材质决定音色（越硬越亮越短），事件决定长度和形状。
pub fn placeholder(key: &str) -> Clip {
    placeholder_variant(key, 0)
}

/// 同一个音效名的第 `variant` 个变体：噪声种子不同，听起来不单调。
pub fn placeholder_variant(key: &str, variant: u32) -> Clip {
    if key == "horn" {
        return horn();
    }
    if key == "bell" {
        return bell();
    }
    if key == "turbine" {
        return turbine();
    }
    let (head, tail) = key.split_once('.').unwrap_or((key, ""));
    // 低通系数：越大越亮。
    let bright = match tail {
        "stone" | "metal" | "glass" => 0.55,
        "wood" => 0.3,
        "sand" | "grass" => 0.18,
        "dirt" => 0.12,
        "water" => 0.1,
        _ if head == "rain" => 0.7,
        _ if head == "thunder" => 0.03,
        _ => 0.25,
    };
    let (secs, tone) = match head {
        "step" => (0.09, 0.0),
        "dig" => (0.07, 0.0),
        "break" => (0.18, 0.0),
        "place" => (0.1, 0.0),
        "land" => (0.14, 0.0),
        "splash" => (0.3, 0.0),
        "hurt" => (0.25, 180.0),
        "death" => (0.7, 110.0),
        "eat" => (0.12, 0.0),
        "rain" => (0.5, 0.0),
        "thunder" => (1.8, 0.0),
        _ => (0.06, 880.0),
    };
    let n = (secs * RATE as f32) as usize;
    let mut noise = Noise(seed_of(key).wrapping_add(variant.wrapping_mul(0x9E37_79B9)) | 1);
    let mut low = 0.0f32;
    let samples = (0..n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let env = match head {
                // 雨点：两头淡入淡出，中间平稳，接着播不断档。
                "rain" => (t * 12.0).min(1.0) * ((1.0 - t) * 12.0).min(1.0) * 0.5,
                // 雷声：快起慢落，带一点滚动的起伏。
                "thunder" => {
                    let roll = 0.75 + 0.25 * (t * 23.0).sin();
                    (t * 30.0).min(1.0) * (1.0 - t).powi(2) * roll * 2.2
                }
                _ => (1.0 - t).powi(2) * (t * 40.0).min(1.0),
            };
            low += bright * (noise.next() - low);
            let hum = if tone > 0.0 {
                let f = tone * (1.0 - 0.4 * t);
                (std::f32::consts::TAU * f * i as f32 / RATE as f32).sin()
            } else {
                0.0
            };
            (low * 1.6 + hum * 0.6) * env * 0.8
        })
        .collect();
    Clip {
        rate: RATE,
        samples,
    }
}

/// 蜂鸣器提示音：高低两个音各 0.25 秒，带一点奇次泛音，两头淡入淡出。
fn horn() -> Clip {
    let each = (0.25 * RATE as f32) as usize;
    let samples = [660.0f32, 520.0]
        .into_iter()
        .flat_map(|f| {
            (0..each).map(move |i| {
                let t = i as f32 / each as f32;
                let env = (t * 25.0).min(1.0) * ((1.0 - t) * 25.0).min(1.0);
                let a = std::f32::consts::TAU * f * i as f32 / RATE as f32;
                (a.sin() + (3.0 * a).sin() / 3.0) * env * 0.5
            })
        })
        .collect();
    Clip {
        rate: RATE,
        samples,
    }
}

/// 汽轮机嗡鸣一段的长度，和两段起点相隔的长度（秒）：差出来的一截前一段淡出、后一段淡入。
const TURBINE_S: f32 = 2.5;
/// 每隔这么久接上下一段，音量不起伏（秒，按原音高）。
pub const TURBINE_STEP_S: f32 = 2.0;

/// 汽轮机：低频嗡鸣加一层气流声。各音在 [`TURBINE_STEP_S`] 里都是整数个周期，叠着接上时对得齐。
fn turbine() -> Clip {
    const TONES: [(f32, f32); 5] = [
        (50.0, 0.30),
        (100.0, 0.34),
        (150.0, 0.14),
        (300.0, 0.07),
        (437.0, 0.04),
    ];
    let rate = RATE as f32;
    let (n, edge) = ((TURBINE_S * rate) as usize, TURBINE_S - TURBINE_STEP_S);
    let mut noise = Noise(seed_of("turbine"));
    let mut low = 0.0f32;
    let samples = (0..n)
        .map(|i| {
            let t = i as f32 / rate;
            low += (noise.next() - low) * 0.12;
            let hum: f32 = TONES
                .iter()
                .map(|(f, loud)| (std::f32::consts::TAU * f * t).sin() * loud)
                .sum();
            let env = (t / edge).min(1.0) * ((TURBINE_S - t) / edge).min(1.0);
            (hum + low * 0.35) * env * 0.6
        })
        .collect();
    Clip {
        rate: RATE,
        samples,
    }
}

/// 钟声：几个不成整数倍的泛音，越高的散得越快。
fn bell() -> Clip {
    const PARTIALS: [(f32, f32); 6] = [
        (0.5, 0.35),
        (1.0, 1.0),
        (1.2, 0.5),
        (2.0, 0.6),
        (2.7, 0.3),
        (4.1, 0.2),
    ];
    let n = (3.2 * RATE as f32) as usize;
    let samples = (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let sum: f32 = PARTIALS
                .iter()
                .map(|(ratio, loud)| {
                    let tone = (std::f32::consts::TAU * 330.0 * ratio * t).sin();
                    tone * loud * (-t * (0.7 + 0.9 * ratio)).exp()
                })
                .sum();
            let edge = (t * 400.0).min(1.0) * ((3.2 - t) * 8.0).min(1.0);
            sum * edge * 0.3
        })
        .collect();
    Clip {
        rate: RATE,
        samples,
    }
}

/// 变调：改变播放速度，`pitch` 大于 1 更高更短。简单线性插值。
pub fn repitch(clip: &Clip, pitch: f32) -> Clip {
    let p = pitch.clamp(0.25, 4.0);
    let n = (clip.samples.len() as f32 / p) as usize;
    let samples = (0..n)
        .map(|i| {
            let x = i as f32 * p;
            let i0 = x as usize;
            let f = x - i0 as f32;
            let a = clip.samples.get(i0).copied().unwrap_or(0.0);
            let b = clip.samples.get(i0 + 1).copied().unwrap_or(a);
            a + (b - a) * f
        })
        .collect();
    Clip {
        rate: clip.rate,
        samples,
    }
}
