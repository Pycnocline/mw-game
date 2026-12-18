//! 各平台读取本进程所有线程的累计 CPU 时间。出错的线程直接跳过。
//!
//! Windows 与 macOS 用手写的系统调用声明，不引入外部依赖。这些声明只在对应平台编译。

pub struct Raw {
    pub tid: u64,
    pub name: String,
    /// 用户态加内核态的累计 CPU 时间，微秒。
    pub cpu_us: u64,
}

#[cfg(target_os = "linux")]
pub fn read() -> Vec<Raw> {
    let Ok(dir) = std::fs::read_dir("/proc/self/task") else {
        return Vec::new();
    };
    dir.flatten()
        .filter_map(|entry| {
            let tid = entry.file_name().to_str()?.parse::<u64>().ok()?;
            let text = std::fs::read_to_string(entry.path().join("stat")).ok()?;
            let (name, ticks) = crate::threads::parse_stat(&text)?;
            Some(Raw {
                tid,
                name,
                cpu_us: ticks * 10_000,
            })
        })
        .collect()
}

#[cfg(windows)]
pub fn read() -> Vec<Raw> {
    use std::ffi::c_void;
    #[repr(C)]
    struct Entry {
        size: u32,
        usage: u32,
        tid: u32,
        owner: u32,
        base_pri: i32,
        delta_pri: i32,
        flags: u32,
    }
    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct FileTime {
        lo: u32,
        hi: u32,
    }
    impl FileTime {
        fn hundred_ns(self) -> u64 {
            (u64::from(self.hi) << 32) | u64::from(self.lo)
        }
    }
    extern "system" {
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> *mut c_void;
        fn Thread32First(snap: *mut c_void, e: *mut Entry) -> i32;
        fn Thread32Next(snap: *mut c_void, e: *mut Entry) -> i32;
        fn GetCurrentProcessId() -> u32;
        fn OpenThread(access: u32, inherit: i32, tid: u32) -> *mut c_void;
        fn GetThreadTimes(
            h: *mut c_void,
            c: *mut FileTime,
            e: *mut FileTime,
            k: *mut FileTime,
            u: *mut FileTime,
        ) -> i32;
        fn GetThreadDescription(h: *mut c_void, out: *mut *mut u16) -> i32;
        fn LocalFree(p: *mut c_void) -> *mut c_void;
        fn CloseHandle(h: *mut c_void) -> i32;
    }
    const SNAP_THREAD: u32 = 0x4;
    const QUERY_LIMITED: u32 = 0x0800;
    let mut out = Vec::new();
    // SAFETY: 只调用只读的系统查询；句柄用完即关，结构体按文档布局声明。
    unsafe {
        let snap = CreateToolhelp32Snapshot(SNAP_THREAD, 0);
        if snap.is_null() || snap as isize == -1 {
            return out;
        }
        let pid = GetCurrentProcessId();
        let mut e = Entry {
            size: std::mem::size_of::<Entry>() as u32,
            usage: 0,
            tid: 0,
            owner: 0,
            base_pri: 0,
            delta_pri: 0,
            flags: 0,
        };
        let mut more = Thread32First(snap, &mut e) != 0;
        while more {
            if e.owner == pid {
                let h = OpenThread(QUERY_LIMITED, 0, e.tid);
                if !h.is_null() {
                    let (mut c, mut x, mut k, mut u) = Default::default();
                    if GetThreadTimes(h, &mut c, &mut x, &mut k, &mut u) != 0 {
                        let mut name = String::new();
                        let mut wide: *mut u16 = std::ptr::null_mut();
                        if GetThreadDescription(h, &mut wide) >= 0 && !wide.is_null() {
                            let len = (0..).take_while(|&i| *wide.add(i) != 0).count();
                            name = String::from_utf16_lossy(std::slice::from_raw_parts(wide, len));
                            LocalFree(wide.cast());
                        }
                        let ft: FileTime = k;
                        out.push(Raw {
                            tid: u64::from(e.tid),
                            name: if name.is_empty() {
                                format!("thread-{}", e.tid)
                            } else {
                                name
                            },
                            cpu_us: (ft.hundred_ns() + u.hundred_ns()) / 10,
                        });
                    }
                    CloseHandle(h);
                }
            }
            more = Thread32Next(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
    out
}

#[cfg(target_os = "macos")]
pub fn read() -> Vec<Raw> {
    use std::ffi::{c_char, c_int, c_void};
    #[repr(C)]
    struct BasicInfo {
        user_s: i32,
        user_us: i32,
        sys_s: i32,
        sys_us: i32,
        cpu_usage: i32,
        policy: i32,
        run_state: i32,
        flags: i32,
        suspend: i32,
        sleep: i32,
    }
    extern "C" {
        static mach_task_self_: u32;
        fn task_threads(task: u32, list: *mut *mut u32, count: *mut u32) -> c_int;
        fn thread_info(t: u32, flavor: c_int, info: *mut c_int, count: *mut u32) -> c_int;
        fn mach_port_deallocate(task: u32, name: u32) -> c_int;
        fn vm_deallocate(task: u32, addr: usize, size: usize) -> c_int;
        fn pthread_from_mach_thread_np(t: u32) -> *mut c_void;
        fn pthread_getname_np(t: *mut c_void, buf: *mut c_char, len: usize) -> c_int;
    }
    const BASIC_INFO: c_int = 3;
    let mut out = Vec::new();
    // SAFETY: 只读查询；线程端口与列表内存按 Mach 约定释放。
    unsafe {
        let task = mach_task_self_;
        let (mut list, mut count) = (std::ptr::null_mut(), 0u32);
        if task_threads(task, &mut list, &mut count) != 0 {
            return out;
        }
        for i in 0..count as usize {
            let t = *list.add(i);
            let mut info: BasicInfo = std::mem::zeroed();
            let mut n = (std::mem::size_of::<BasicInfo>() / 4) as u32;
            if thread_info(t, BASIC_INFO, (&mut info as *mut BasicInfo).cast(), &mut n) == 0 {
                let mut buf = [0 as c_char; 64];
                let p = pthread_from_mach_thread_np(t);
                if !p.is_null() {
                    pthread_getname_np(p, buf.as_mut_ptr(), buf.len());
                }
                let name = std::ffi::CStr::from_ptr(buf.as_ptr())
                    .to_string_lossy()
                    .into_owned();
                let secs = (info.user_s as i64 + info.sys_s as i64) as u64;
                let micros = (info.user_us as i64 + info.sys_us as i64) as u64;
                out.push(Raw {
                    tid: u64::from(t),
                    name: if name.is_empty() {
                        format!("thread-{t}")
                    } else {
                        name
                    },
                    cpu_us: secs * 1_000_000 + micros,
                });
            }
            mach_port_deallocate(task, t);
        }
        vm_deallocate(task, list as usize, count as usize * 4);
    }
    out
}

#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
pub fn read() -> Vec<Raw> {
    Vec::new()
}
