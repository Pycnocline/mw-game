//! 最简单的 WAV：16 位整数 PCM，单声道或双声道。资源包里的音效就用这种格式，
//! 不依赖解码库；以后要支持别的格式，加在后端那一层。

use crate::synth::Clip;

impl Clip {
    /// 编码成 16 位单声道 PCM WAV。
    pub fn to_wav(&self) -> Vec<u8> {
        let data_len = (self.samples.len() * 2) as u32;
        let mut out = Vec::with_capacity(44 + data_len as usize);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + data_len).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes()); // PCM
        out.extend_from_slice(&1u16.to_le_bytes()); // 单声道
        out.extend_from_slice(&self.rate.to_le_bytes());
        out.extend_from_slice(&(self.rate * 2).to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&data_len.to_le_bytes());
        for v in &self.samples {
            let i = (v.clamp(-1.0, 1.0) * 32767.0).round() as i16;
            out.extend_from_slice(&i.to_le_bytes());
        }
        out
    }

    /// 解码 16 位 PCM WAV，双声道取平均混成单声道。
    pub fn from_wav(bytes: &[u8]) -> Result<Self, String> {
        let u16_at = |i: usize| {
            bytes
                .get(i..i + 2)
                .map(|b| u16::from_le_bytes([b[0], b[1]]))
        };
        let u32_at = |i: usize| {
            bytes
                .get(i..i + 4)
                .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        };
        if bytes.get(0..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
            return Err("不是 WAV 文件".into());
        }
        let (mut pos, mut fmt, mut data) = (12, None, None);
        while pos + 8 <= bytes.len() {
            let id = &bytes[pos..pos + 4];
            let len = u32_at(pos + 4).ok_or("块头不完整")? as usize;
            let body = pos + 8;
            let end = (body + len).min(bytes.len());
            match id {
                b"fmt " => {
                    fmt = Some((
                        u16_at(body),
                        u16_at(body + 2),
                        u32_at(body + 4),
                        u16_at(body + 14),
                    ))
                }
                b"data" => data = Some(&bytes[body..end]),
                _ => {}
            }
            pos = body + len + (len & 1);
        }
        let (Some((Some(format), Some(ch), Some(rate), Some(bits))), Some(data)) = (fmt, data)
        else {
            return Err("缺少 fmt 或 data 块".into());
        };
        if format != 1 || bits != 16 || !(1..=2).contains(&ch) || rate == 0 {
            return Err("只支持 16 位整数 PCM，单声道或双声道".into());
        }
        let frames = data.len() / (2 * usize::from(ch));
        let samples = (0..frames)
            .map(|f| {
                let sum: f32 = (0..usize::from(ch))
                    .map(|c| {
                        let i = (f * usize::from(ch) + c) * 2;
                        f32::from(i16::from_le_bytes([data[i], data[i + 1]])) / 32768.0
                    })
                    .sum();
                sum / f32::from(ch)
            })
            .collect();
        Ok(Self { rate, samples })
    }
}
