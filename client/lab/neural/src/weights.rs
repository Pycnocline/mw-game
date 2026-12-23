//! `.mwnn` 权重文件：4 字节 `MWNN`、版本、JSON 头，随后紧排小端 `f32`。写出端见 `export.py`。

use serde_json::Value;

/// 文件版本。
const VERSION: u32 = 1;
/// 权重再大就不是这类小网络了，多半是给错了文件。
const LIMIT: usize = 16 << 20;

/// 读进内存的一份权重。
#[derive(Debug)]
pub struct Weights {
    /// 网络结构名，决定用哪套着色器。
    pub arch: String,
    tensors: Vec<(String, Vec<usize>, Vec<f32>)>,
}

impl Weights {
    /// 解析整个文件；任何一处不符都给出原因，不做猜测。
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let bad = |why: &str| Err(format!("权重文件{why}"));
        if bytes.len() < 12 || &bytes[..4] != b"MWNN" {
            return bad("开头不对");
        }
        if bytes.len() > LIMIT {
            return bad("过大");
        }
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        if word(4) != VERSION {
            return bad("版本不符");
        }
        let end = 12usize.saturating_add(word(8) as usize);
        let Some(head) = bytes.get(12..end) else {
            return bad("头部不完整");
        };
        let head: Value = serde_json::from_slice(head).map_err(|e| format!("权重文件头部：{e}"))?;
        let (Some(arch), Some(list)) = (head["arch"].as_str(), head["tensors"].as_array()) else {
            return bad("头部缺字段");
        };
        let mut body = &bytes[end..];
        let mut tensors = Vec::new();
        for item in list {
            let name = item["name"].as_str();
            let shape: Option<Vec<usize>> = item["shape"]
                .as_array()
                .and_then(|s| s.iter().map(|v| v.as_u64().map(|v| v as usize)).collect());
            let (Some(name), Some(shape)) = (name, shape) else {
                return bad("张量描述不完整");
            };
            let size = shape
                .iter()
                .try_fold(4usize, |n, v| n.checked_mul(*v))
                .filter(|n| *n <= body.len());
            let Some(size) = size else {
                return bad("数据不够长");
            };
            let data: Vec<f32> = body[..size]
                .chunks_exact(4)
                .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
                .collect();
            if data.iter().any(|v| !v.is_finite()) {
                return bad("含非有限值");
            }
            body = &body[size..];
            tensors.push((name.to_string(), shape, data));
        }
        if !body.is_empty() {
            return bad("尾部有多余数据");
        }
        Ok(Self {
            arch: arch.to_string(),
            tensors,
        })
    }

    /// 某个张量的形状。
    pub(crate) fn shape(&self, name: &str) -> Option<&[usize]> {
        let found = self.tensors.iter().find(|t| t.0 == name);
        found.map(|t| t.1.as_slice())
    }

    /// 按给定顺序取出各张量并首尾相接，名字或形状不符就拒绝。
    pub(crate) fn flatten(&self, layout: &[(&str, &[usize])]) -> Result<Vec<f32>, String> {
        if layout.len() != self.tensors.len() {
            return Err(format!("权重张量应有 {} 个", layout.len()));
        }
        let mut out = Vec::new();
        for (name, shape) in layout {
            let found = self.tensors.iter().find(|t| t.0 == *name);
            let Some((_, _, data)) = found.filter(|t| t.1 == *shape) else {
                return Err(format!("权重缺少 {name} 或形状不符"));
            };
            out.extend_from_slice(data);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(head: &str, body: &[f32]) -> Vec<u8> {
        let mut out = b"MWNN".to_vec();
        out.extend(1u32.to_le_bytes());
        out.extend((head.len() as u32).to_le_bytes());
        out.extend(head.as_bytes());
        out.extend(body.iter().flat_map(|v| v.to_le_bytes()));
        out
    }

    const HEAD: &str = r#"{"arch":"a","tensors":[{"name":"w","shape":[2]}]}"#;

    #[test]
    fn reads_and_checks_the_layout() {
        let w = Weights::parse(&file(HEAD, &[1., 2.])).unwrap();
        assert_eq!(w.arch, "a");
        assert_eq!(w.flatten(&[("w", &[2])]).unwrap(), [1., 2.]);
        assert!(w.flatten(&[("w", &[1, 2])]).is_err());
    }

    #[test]
    fn rejects_broken_files() {
        for bytes in [
            Vec::new(),
            file(HEAD, &[1.]),
            file(HEAD, &[1., 2., 3.]),
            file(HEAD, &[1., f32::NAN]),
            file("{}", &[]),
        ] {
            assert!(Weights::parse(&bytes).is_err());
        }
    }
}
