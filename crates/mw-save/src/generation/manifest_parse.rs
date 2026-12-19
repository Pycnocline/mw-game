//! 清单文本的解析与一致性校验：版本闸门、重复记录、文件归属。

use super::manifest::{bad, FileRef, Manifest, MAGIC, MAX_VERSION};
use super::names::{self, is_main, valid_domain, valid_slug, Pos3, MAIN_DIM};
use crate::error::SaveError;
use crate::region::checksum;
use std::collections::{BTreeMap, BTreeSet};

fn put<K: Ord, V>(map: &mut BTreeMap<K, V>, k: K, v: V) -> Result<(), SaveError> {
    match map.insert(k, v) {
        None => Ok(()),
        Some(_) => Err(bad("重复的记录")),
    }
}

fn once<T>(slot: &mut Option<T>, v: T) -> Result<(), SaveError> {
    match slot.replace(v) {
        None => Ok(()),
        Some(_) => Err(bad("重复的头部行")),
    }
}

/// 文件名里的代号：最后一个 `.` 之前的数字段。
fn gen_in(name: &str, ext: &str) -> Option<u64> {
    name.strip_suffix(ext)?.rsplit_once('.')?.1.parse().ok()
}

impl Manifest {
    /// 解析并校验。版本高于本程序支持的返回 [`SaveError::Version`]（调用方必须拒绝打开，
    /// 不能退回上一代）；其余任何不一致都按损坏处理。
    pub fn from_text(text: &str) -> Result<Self, SaveError> {
        // 版本先于校验和判断：将来的格式可以连尾行都不同。
        let head = text.lines().next().unwrap_or("");
        let version: u32 = head
            .strip_prefix(MAGIC)
            .and_then(|r| r.strip_prefix(' '))
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| bad("文件头不对"))?;
        if version > MAX_VERSION {
            return Err(SaveError::Version(version));
        }
        if version < 2 {
            return Err(bad("版本无效"));
        }
        let cut = text.rfind("checksum ").ok_or_else(|| bad("缺少校验和行"))?;
        let (body, tail) = text.split_at(cut);
        let want = tail
            .trim_end()
            .strip_prefix("checksum ")
            .and_then(|h| u32::from_str_radix(h, 16).ok())
            .ok_or_else(|| bad("校验和行不对"))?;
        if checksum(body.as_bytes()) != want {
            return Err(bad("校验不符"));
        }
        let m = Self::parse_body(body.lines().skip(1))?;
        m.validate(version)?;
        Ok(m)
    }

    fn parse_body<'a>(lines: impl Iterator<Item = &'a str>) -> Result<Self, SaveError> {
        let (mut gen, mut prev, mut time, mut meta) = (None, None, None, None);
        let mut m = Manifest {
            gen: 0,
            prev: None,
            time_ms: 0,
            meta: FileRef {
                name: String::new(),
                len: 0,
                sum: 0,
            },
            regions: BTreeMap::new(),
            domains: BTreeMap::new(),
            dims: BTreeSet::new(),
            dim_regions: BTreeMap::new(),
            dim_domains: BTreeMap::new(),
        };
        for line in lines {
            let w: Vec<&str> = line.split(' ').collect();
            let num = |s: &str| s.parse::<u64>().map_err(|_| bad("数字不对"));
            let file = |n: &str, l: &str, s: &str| -> Result<FileRef, SaveError> {
                let sum = u32::from_str_radix(s, 16).map_err(|_| bad("校验和不对"))?;
                Ok(FileRef {
                    name: n.into(),
                    len: num(l)?,
                    sum,
                })
            };
            let pos = |x: &str, y: &str, z: &str| -> Result<Pos3, SaveError> {
                let p = [x, y, z].map(|v| v.parse::<i32>());
                let [Ok(x), Ok(y), Ok(z)] = p else {
                    return Err(bad("区域坐标不对"));
                };
                Ok([x, y, z])
            };
            match w.as_slice() {
                ["gen", n] => once(&mut gen, num(n)?)?,
                ["prev", "none"] => once(&mut prev, None)?,
                ["prev", n] => once(&mut prev, Some(num(n)?))?,
                ["time_ms", n] => once(&mut time, num(n)?)?,
                ["dim", d] => {
                    if !m.dims.insert((*d).to_string()) {
                        return Err(bad("重复声明维度"));
                    }
                }
                ["meta", n, l, s] => once(&mut meta, file(n, l, s)?)?,
                ["region", x, y, z, n, l, s] => put(&mut m.regions, pos(x, y, z)?, file(n, l, s)?)?,
                ["region", d, x, y, z, n, l, s] => {
                    put(
                        &mut m.dim_regions,
                        ((*d).into(), pos(x, y, z)?),
                        file(n, l, s)?,
                    )?;
                }
                ["domain", d, n, l, s] => put(&mut m.domains, (*d).into(), file(n, l, s)?)?,
                ["domain", dim, d, n, l, s] => {
                    put(
                        &mut m.dim_domains,
                        ((*dim).into(), (*d).into()),
                        file(n, l, s)?,
                    )?;
                }
                _ => return Err(bad("未知行")),
            }
        }
        m.gen = gen.ok_or_else(|| bad("缺 gen"))?;
        m.prev = prev.ok_or_else(|| bad("缺 prev"))?;
        m.time_ms = time.ok_or_else(|| bad("缺 time_ms"))?;
        m.meta = meta.ok_or_else(|| bad("缺 meta"))?;
        Ok(m)
    }

    /// 清单自身必须自洽：维度声明合法、每个文件属于它所在的记录、同一文件不被引用两次。
    /// 文件可以来自历史代（继承），但代号必须在 `1..=gen` 内。
    fn validate(&self, version: u32) -> Result<(), SaveError> {
        if self.gen == 0 || self.prev.is_some_and(|p| p >= self.gen) {
            return Err(bad("代号不合法"));
        }
        if (version == 3) == self.dims.is_empty() {
            return Err(bad("清单版本与维度声明不符"));
        }
        if self.dims.iter().any(|d| !valid_slug(d) || is_main(d)) {
            return Err(bad("维度声明不合法"));
        }
        let ok_gen = |g: Option<u64>| g.is_some_and(|g| (1..=self.gen).contains(&g));
        let mut seen = BTreeSet::new();
        let mut claim = |f: &FileRef, expect: &dyn Fn(u64) -> String, ext: &str| {
            let g = gen_in(&f.name, ext);
            let owned = ok_gen(g) && g.is_some_and(|g| expect(g) == f.name);
            if owned && seen.insert(f.name.clone()) {
                Ok(())
            } else {
                Err(bad(&format!("文件归属不符或重复引用：{}", f.name)))
            }
        };
        claim(&self.meta, &names::meta_name, ".txt")?;
        for (p, f) in &self.regions {
            claim(f, &|g| names::region_name(MAIN_DIM, *p, g), ".mwr")?;
        }
        for (d, f) in &self.domains {
            if !valid_domain(d) {
                return Err(bad("域名不合法"));
            }
            claim(f, &|g| names::domain_name(MAIN_DIM, d, g), ".mws")?;
        }
        for ((dim, p), f) in &self.dim_regions {
            if !self.dims.contains(dim) {
                return Err(bad("文件属于未声明的维度"));
            }
            claim(f, &|g| names::region_name(dim, *p, g), ".mwr")?;
        }
        for ((dim, d), f) in &self.dim_domains {
            if !self.dims.contains(dim) {
                return Err(bad("文件属于未声明的维度"));
            }
            if !valid_domain(d) {
                return Err(bad("域名不合法"));
            }
            claim(f, &|g| names::domain_name(dim, d, g), ".mws")?;
        }
        Ok(())
    }
}
