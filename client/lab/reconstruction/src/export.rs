//! 顺序写入两遍数据，完整成功后才发布清单。中断的目录不会被训练端发现。
use super::{reference, Options, Settings};
use half::f16;
use mw_graphics::{training::Sample, Renderer};
use mw_scene::scene::Frame;
use serde_json::{json, Value};
use std::{env, fs, path::Path, process::Command};

pub(super) struct Clip<'a> {
    pub split: &'a str,
    pub scene: &'a str,
    pub path: &'a str,
    pub seed: u64,
    pub settings: Settings,
    /// 训练集默认不写对照；要把现有算法的输出当网络输入时打开。
    pub compare: bool,
    pub options: Options,
}

fn git(args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err("请从包含提交历史的源码目录导出".into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn write(path: &Path, data: &[u8]) -> Result<(), String> {
    fs::write(path, data).map_err(|e| format!("{}：{e}", path.display()))
}

impl Clip<'_> {
    pub fn write<'a>(
        &self,
        root: &Path,
        gpu: &mut Renderer,
        camera: impl Fn(u32) -> Frame<'a>,
        animate: impl Fn(&mut Renderer, u32) -> Result<(), String>,
    ) -> Result<(), String> {
        let Settings {
            display,
            frames,
            grid,
        } = self.settings;
        let engine = git(&["rev-parse", "HEAD"])?;
        let dirty = !git(&["status", "--porcelain"])?.is_empty();
        let parent = root.join(self.split).join(self.scene);
        fs::create_dir_all(&parent).map_err(|e| e.to_string())?;
        let dir = parent.join(format!("{}-{}", self.seed, self.path));
        fs::create_dir(&dir).map_err(|e| format!("{}：{e}", dir.display()))?;
        let cameras: Vec<_> = (0..frames).map(camera).collect();
        let mut records = Vec::new();
        let compare = self.compare;
        // 先录真实时域序列，之后完全关闭时域并在同一时刻做均匀超采样。
        for temporal in [true, false] {
            let size = if temporal {
                display
            } else {
                display.map(|n| n * grid)
            };
            let mut pass =
                gpu.capture_sequence(size, temporal, (compare || self.options.paired) && temporal)?;
            for (index, frame) in cameras.iter().enumerate() {
                let folder = dir.join(format!("{index:04}"));
                animate(pass.renderer(), index as u32)?;
                let sample = pass.draw(frame)?;
                if temporal {
                    fs::create_dir(&folder).map_err(|e| e.to_string())?;
                    records.push(inputs(
                        &folder,
                        index,
                        frame,
                        sample,
                        compare,
                        self.options.paired,
                    )?);
                } else {
                    let rgb = reference::resolve(&sample.color, display, grid)?;
                    write(&folder.join("reference.rgb32f"), &rgb)?;
                }
            }
        }
        let device = gpu.gpu_report();
        let args = env::args().collect::<Vec<_>>();
        let mut variables = serde_json::Map::new();
        if self.split == "vista" {
            for k in [
                "MW_VISTA",
                "MW_GLOW",
                "MW_SIZE",
                "MW_STEPS",
                "MW_VISTA_PAIRS",
            ] {
                if let Ok(v) = env::var(k) {
                    variables.insert(k.to_string(), json!(v));
                }
            }
        }
        let mut manifest = json!({
            "version": 1, "engine": engine, "dirty": dirty, "command": args, "env": variables,
            "device": { "name": device.name, "backend": device.backend, "driver": device.driver_info },
            "split": self.split, "scene": self.scene, "path": self.path, "seed": self.seed,
            "display": display, "render": display.map(|n| n / 2), "linear": true,
            "reference_spp": grid * grid, "frames": records,
        });
        if self.options.paired || self.options.extra {
            manifest["paired"] = json!(self.options.paired);
            manifest["extra"] = json!(self.options.extra);
        }
        let tmp = dir.join("manifest.tmp");
        write(
            &tmp,
            &serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?,
        )?;
        fs::rename(tmp, dir.join("manifest.json")).map_err(|e| e.to_string())?;
        eprintln!("已写入 {}，{frames} 帧", dir.display());
        Ok(())
    }
}

fn inputs(
    dir: &Path,
    index: usize,
    frame: &Frame<'_>,
    sample: Sample,
    compare: bool,
    paired: bool,
) -> Result<Value, String> {
    let t = sample.temporal.ok_or("缺少时域样本")?;
    let v = t.view;
    let exposure = f16::from_bits(t.exposure).to_f32();
    if !exposure.is_finite() || exposure <= 0. || (index == 0 && !v.reset) {
        return Err("曝光或首帧历史无效".into());
    }
    write(&dir.join("color.rgba16f"), &sample.color)?;
    write(&dir.join("depth.f32"), &t.depth)?;
    write(&dir.join("motion.rg16f"), &t.motion)?;
    write(&dir.join("reactive.r8"), &t.reactive)?;
    if compare {
        write(
            &dir.join("own.rgba16f"),
            t.own.as_deref().ok_or("缺少自研基线")?,
        )?;
    }
    if paired && t.general.is_none() {
        return Err("缺少同帧通用超分，不能录制配对训练样本".into());
    }
    if let Some(general) = t.general {
        write(&dir.join("general.rgba16f"), &general)?;
    }
    Ok(json!({
        "index": index, "seconds": frame.seconds, "eye": frame.eye.to_array(),
        "forward": frame.forward.to_array(), "up": frame.up.to_array(),
        "jitter": v.jitter, "reprojection": v.reprojection, "near": v.near, "far": v.far,
        "fovy": v.fovy, "delta_ms": v.delta_ms, "reset": v.reset, "exposure": exposure,
    }))
}
