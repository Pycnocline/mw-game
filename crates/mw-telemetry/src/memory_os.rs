//! 本进程现在占用的内存。读不到时返回 `None`。
//!
//! 各系统的口径略有不同，适合看同一次运行里的涨跌，不适合跨系统比大小。

/// 常驻内存，字节。
#[cfg(target_os = "linux")]
pub fn process_memory() -> Option<u64> {
    resident(&std::fs::read_to_string("/proc/self/status").ok()?)
}

/// 从 `/proc/self/status` 里取常驻内存。
#[cfg(target_os = "linux")]
fn resident(status: &str) -> Option<u64> {
    let line = status.lines().find_map(|l| l.strip_prefix("VmRSS:"))?;
    let kb: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
    Some(kb * 1024)
}

/// 私有内存，字节。窗口最小化时系统会收走常驻部分，私有内存不受影响。
#[cfg(windows)]
pub fn process_memory() -> Option<u64> {
    use std::ffi::c_void;
    /// 系统的 `PROCESS_MEMORY_COUNTERS_EX`。
    #[repr(C)]
    #[derive(Default)]
    struct Counters {
        size: u32,
        faults: u32,
        /// 依次是常驻峰值、常驻、四项池用量、页面文件用量和峰值。
        sizes: [usize; 8],
        private: usize,
    }
    extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn K32GetProcessMemoryInfo(h: *mut c_void, out: *mut Counters, size: u32) -> i32;
    }
    let size = std::mem::size_of::<Counters>() as u32;
    let mut c = Counters {
        size,
        ..Default::default()
    };
    // SAFETY: 只读查询自己的进程；伪句柄不用关，结构体按文档布局声明并给了大小。
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, size) };
    (ok != 0).then_some(c.private as u64)
}

/// 常驻内存，字节。
#[cfg(target_os = "macos")]
pub fn process_memory() -> Option<u64> {
    /// 系统的 `mach_task_basic_info`。
    #[repr(C)]
    #[derive(Default)]
    struct Info {
        virtual_size: u64,
        resident: u64,
        resident_max: u64,
        times: [i32; 4],
        policy: i32,
        suspended: i32,
    }
    extern "C" {
        static mach_task_self_: u32;
        fn task_info(task: u32, flavor: u32, out: *mut Info, count: *mut u32) -> i32;
    }
    const BASIC: u32 = 20;
    let mut info = Info::default();
    // 长度按 32 位的个数计。
    let mut count = (std::mem::size_of::<Info>() / 4) as u32;
    // SAFETY: 只读查询自己的进程；结构体按系统头文件的布局声明，长度一并给出。
    let result = unsafe { task_info(mach_task_self_, BASIC, &mut info, &mut count) };
    (result == 0).then_some(info.resident)
}

/// 其他系统读不到。
#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
pub fn process_memory() -> Option<u64> {
    None
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn reads_the_resident_line_and_a_real_process() {
        assert_eq!(resident("VmPeak:\t 9 kB\nVmRSS:\t   12 kB\n"), Some(12_288));
        assert_eq!(resident("VmRSS: 多少"), None);
        let before = process_memory().expect("自己的内存");
        let block = vec![1u8; 64 << 20];
        let after = process_memory().expect("自己的内存");
        assert!(after > before + (32 << 20), "{before} {after}");
        drop(block);
    }
}
