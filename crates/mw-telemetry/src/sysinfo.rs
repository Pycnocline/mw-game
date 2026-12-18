//! 硬件与软件环境的详细参数。不含主机名、用户名等个人信息。

use serde_json::{json, Value};
use std::fs;

#[derive(Clone, Debug, Default)]
pub struct GpuInfo {
    pub name: String,
    pub vendor_id: u32,
    pub device_id: u32,
    /// discrete / integrated / virtual / cpu / other
    pub device_type: String,
    /// vulkan / metal / dx12 / gl
    pub backend: String,
    pub driver: String,
    pub driver_info: String,
    /// 其他上限与特性，键值由渲染器自选，例如最大纹理边长。
    pub limits: Vec<(String, String)>,
}

#[derive(Clone, Debug, Default)]
pub struct SystemInfo {
    pub os: String,
    pub os_version: String,
    pub kernel: String,
    pub arch: String,
    pub cpu_model: String,
    pub cpu_logical: usize,
    pub cpu_physical: Option<usize>,
    pub cpu_max_mhz: Option<u64>,
    pub cpu_cache_kb: Option<u64>,
    pub cpu_flags: Vec<String>,
    pub mem_total_kb: Option<u64>,
    pub gpu: Option<GpuInfo>,
    /// 构建信息与会话信息（版本、构建档位、窗口大小、缩放等）。
    pub extra: Vec<(String, String)>,
}

fn field(text: &str, key: &str) -> Option<String> {
    text.lines()
        .find(|l| l.starts_with(key))
        .and_then(|l| l.split_once(':'))
        .map(|(_, v)| v.trim().to_string())
}

fn kb(text: &str, key: &str) -> Option<u64> {
    field(text, key)?.split_whitespace().next()?.parse().ok()
}

fn command(program: &str, args: &[&str]) -> Option<String> {
    let out = std::process::Command::new(program)
        .args(args)
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !s.is_empty()).then_some(s)
}

impl SystemInfo {
    pub fn collect() -> Self {
        let mut s = Self {
            os: std::env::consts::OS.into(),
            arch: std::env::consts::ARCH.into(),
            cpu_logical: std::thread::available_parallelism().map_or(1, |n| n.get()),
            ..Self::default()
        };
        if cfg!(target_os = "linux") {
            s.linux();
        } else if cfg!(target_os = "macos") {
            s.cpu_model =
                command("sysctl", &["-n", "machdep.cpu.brand_string"]).unwrap_or_default();
            s.mem_total_kb = command("sysctl", &["-n", "hw.memsize"])
                .and_then(|v| v.parse::<u64>().ok())
                .map(|b| b / 1024);
            s.cpu_physical =
                command("sysctl", &["-n", "hw.physicalcpu"]).and_then(|v| v.parse().ok());
            s.os_version = command("sw_vers", &["-productVersion"]).unwrap_or_default();
            s.kernel = command("uname", &["-r"]).unwrap_or_default();
        } else if cfg!(target_os = "windows") {
            s.cpu_model = std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_default();
            s.os_version = std::env::var("OS").unwrap_or_default();
        }
        s
    }

    fn linux(&mut self) {
        let cpu = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
        self.cpu_model = field(&cpu, "model name")
            .or_else(|| field(&cpu, "Hardware"))
            .unwrap_or_default();
        self.cpu_cache_kb = kb(&cpu, "cache size");
        self.cpu_flags = field(&cpu, "flags")
            .map(|f| {
                let keep = [
                    "sse4_2", "avx", "avx2", "avx512f", "fma", "neon", "aes", "bmi2",
                ];
                f.split_whitespace()
                    .filter(|x| keep.contains(x))
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default();
        let mut cores: Vec<(String, String)> = Vec::new();
        let (mut pkg, mut core) = (String::new(), String::new());
        for line in cpu.lines() {
            match line.split_once(':') {
                Some((k, v)) if k.trim() == "physical id" => pkg = v.trim().into(),
                Some((k, v)) if k.trim() == "core id" => core = v.trim().into(),
                _ if line.trim().is_empty() && !core.is_empty() => {
                    let id = (pkg.clone(), core.clone());
                    if !cores.contains(&id) {
                        cores.push(id);
                    }
                    core.clear();
                }
                _ => {}
            }
        }
        self.cpu_physical = (!cores.is_empty()).then_some(cores.len());
        self.cpu_max_mhz =
            fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq")
                .ok()
                .and_then(|v| v.trim().parse::<u64>().ok())
                .map(|k| k / 1000);
        let mem = fs::read_to_string("/proc/meminfo").unwrap_or_default();
        self.mem_total_kb = kb(&mem, "MemTotal");
        let rel = fs::read_to_string("/etc/os-release").unwrap_or_default();
        self.os_version = field(&rel.replace('=', ":"), "PRETTY_NAME")
            .map(|v| v.trim_matches('"').into())
            .unwrap_or_default();
        self.kernel = fs::read_to_string("/proc/sys/kernel/osrelease")
            .unwrap_or_default()
            .trim()
            .into();
    }

    pub fn to_json(&self) -> Value {
        let gpu = self.gpu.as_ref().map(|g| {
            let limits: serde_json::Map<String, Value> = g
                .limits
                .iter()
                .map(|(k, v)| (k.clone(), json!(v)))
                .collect();
            json!({
                "name": g.name, "vendor_id": format!("{:#06x}", g.vendor_id),
                "device_id": format!("{:#06x}", g.device_id), "type": g.device_type,
                "backend": g.backend, "driver": g.driver, "driver_info": g.driver_info,
                "limits": limits,
            })
        });
        let extra: serde_json::Map<String, Value> = self
            .extra
            .iter()
            .map(|(k, v)| (k.clone(), json!(v)))
            .collect();
        json!({
            "os": { "name": self.os, "version": self.os_version, "kernel": self.kernel, "arch": self.arch },
            "cpu": {
                "model": self.cpu_model, "logical": self.cpu_logical, "physical": self.cpu_physical,
                "max_mhz": self.cpu_max_mhz, "cache_kb": self.cpu_cache_kb, "flags": self.cpu_flags,
            },
            "memory_total_mb": self.mem_total_kb.map(|k| k / 1024),
            "gpu": gpu,
            "session": extra,
        })
    }
}

/// 当前进程驻留内存（KB）与线程数；不支持的平台返回 `None`。
pub fn process_status() -> (Option<u64>, Option<u64>) {
    let text = fs::read_to_string("/proc/self/status").unwrap_or_default();
    (
        kb(&text, "VmRSS"),
        field(&text, "Threads").and_then(|v| v.parse().ok()),
    )
}
