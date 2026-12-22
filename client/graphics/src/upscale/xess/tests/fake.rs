//! 替身函数表：只记下调用，不画东西。
use super::super::library::{Api, Context, Execute, Init, Size};
use ash::vk;
use std::ffi::{c_char, c_void};
use std::sync::{Mutex, MutexGuard};

/// 替身记下的调用。
#[derive(Default)]
pub(super) struct Log {
    pub(super) steps: Vec<&'static str>,
    pub(super) init: Init,
    pub(super) execute: Execute,
    pub(super) scale: [f32; 2],
    /// 让初始化返回这个码。
    pub(super) init_code: i32,
}

static LOG: Mutex<Option<Log>> = Mutex::new(None);
/// 替身只有一份记录，用到它的测试排队。
static TURN: Mutex<()> = Mutex::new(());

pub(super) fn turn(init_code: i32) -> MutexGuard<'static, ()> {
    let turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    *LOG.lock().unwrap() = Some(Log {
        init_code,
        ..Default::default()
    });
    turn
}

pub(super) fn log<T>(f: impl FnOnce(&mut Log) -> T) -> T {
    f(LOG.lock().unwrap().as_mut().unwrap())
}

struct Names<const N: usize>([*const c_char; N]);
// SAFETY: 只指向静态字符串。
unsafe impl<const N: usize> Sync for Names<N> {}
static NONE: Names<0> = Names([]);
static MUTABLE: Names<1> = Names([ash::ext::mutable_descriptor_type::NAME.as_ptr()]);

unsafe extern "C" fn instance_extensions(
    count: *mut u32,
    names: *mut *const *const c_char,
    version: *mut u32,
) -> i32 {
    unsafe { (*count, *names, *version) = (0, NONE.0.as_ptr(), vk::API_VERSION_1_1) };
    0
}

unsafe extern "C" fn device_extensions(
    _: vk::Instance,
    _: vk::PhysicalDevice,
    count: *mut u32,
    names: *mut *const *const c_char,
) -> i32 {
    unsafe { (*count, *names) = (1, MUTABLE.0.as_ptr()) };
    0
}

/// 与真正的库一样：改写已有的结构，再把新结构接到末尾。
unsafe extern "C" fn device_features(
    _: vk::Instance,
    _: vk::PhysicalDevice,
    chain: *mut *mut c_void,
) -> i32 {
    unsafe {
        let all = (*chain).cast::<vk::PhysicalDeviceFeatures2<'static>>();
        assert_eq!((*all).s_type, vk::StructureType::PHYSICAL_DEVICE_FEATURES_2);
        (*all).features.shader_storage_image_write_without_format = vk::TRUE;
        let mut last = all.cast::<vk::BaseOutStructure<'static>>();
        while !(*last).p_next.is_null() {
            last = (*last).p_next;
        }
        let own = vk::PhysicalDeviceMutableDescriptorTypeFeaturesEXT::default()
            .mutable_descriptor_type(true);
        (*last).p_next = Box::leak(Box::new(own) as Box<_>) as *mut _ as *mut _;
    }
    0
}

unsafe extern "C" fn create(
    _: vk::Instance,
    _: vk::PhysicalDevice,
    device: vk::Device,
    made: *mut Context,
) -> i32 {
    assert_ne!(device, vk::Device::null());
    log(|l| l.steps.push("create"));
    unsafe { *made = 8 as Context };
    0
}

unsafe extern "C" fn destroy(_: Context) -> i32 {
    log(|l| l.steps.push("destroy"));
    0
}

/// 按官方表格：101 为 2.3 倍，102 为 2 倍，其余在这里不接受。
unsafe extern "C" fn input_range(
    _: Context,
    output: *const Size,
    preset: i32,
    best: *mut Size,
    least: *mut Size,
    most: *mut Size,
) -> i32 {
    let ratio = match preset {
        101 => 2.3,
        102 => 2.,
        _ => return -4,
    };
    unsafe {
        let of = |r: f32| Size {
            x: ((*output).x as f32 / r) as u32,
            y: ((*output).y as f32 / r) as u32,
        };
        (*best, *least, *most) = (of(ratio), of(ratio), of(1.));
    }
    0
}

unsafe extern "C" fn velocity_scale(_: Context, x: f32, y: f32) -> i32 {
    log(|l| l.scale = [x, y]);
    0
}

unsafe extern "C" fn init(_: Context, params: *const Init) -> i32 {
    log(|l| {
        l.steps.push("init");
        l.init = unsafe { *params };
        l.init_code
    })
}

unsafe extern "C" fn execute(
    _: Context,
    commands: vk::CommandBuffer,
    params: *const Execute,
) -> i32 {
    assert_ne!(commands, vk::CommandBuffer::null());
    log(|l| {
        l.steps.push("execute");
        l.execute = unsafe { *params };
    });
    0
}

pub(super) const FAKE: Api = Api {
    instance_extensions,
    device_extensions,
    device_features,
    create,
    destroy,
    input_range,
    velocity_scale,
    init,
    execute,
};
