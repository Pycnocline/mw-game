//! 按厂商库的要求创建图形设备。
//!
//! 它要的扩展和特性只能在创建设备时打开，所以玩家选了它才走这里，改选后重启生效。
//! 任何一步不满足都返回原因，由调用方按平常的方式创建设备。
use super::library::{check, copy_names, Library};
use ash::vk;
use wgpu::hal::api::Vulkan;
use wgpu::*;

pub fn open(
    adapter: &Adapter,
    desc: &DeviceDescriptor<'_>,
    library: &Library,
) -> Result<(Device, Queue), String> {
    let api = &library.api;
    // SAFETY: 句柄都取自同一个适配器，只在它存活期间使用；设备按 `wgpu` 自己的要求创建，
    // 只增加扩展和特性；`features` 串起来的结构都活到设备建好。
    unsafe {
        let hal = adapter
            .as_hal::<Vulkan>()
            .ok_or("XeSS-SR 需要 Vulkan 后端")?;
        let shared = hal.shared_instance();
        let (instance, physical) = (shared.raw_instance(), hal.raw_physical_device());

        let (mut count, mut names, mut version) = (0, std::ptr::null(), 0);
        let code = (api.instance_extensions)(&mut count, &mut names, &mut version);
        check("查询实例要求", code)?;
        let absent = copy_names(count, names)
            .into_iter()
            .find(|n| !shared.extensions().contains(n));
        if let Some(name) = absent {
            return Err(format!("缺少 Vulkan 实例扩展 {}", name.to_string_lossy()));
        }
        if shared.instance_api_version() < version {
            return Err("Vulkan 版本太旧，用不了 XeSS-SR".into());
        }

        let (mut count, mut names) = (0, std::ptr::null());
        let code = (api.device_extensions)(instance.handle(), physical, &mut count, &mut names);
        check("查询设备扩展", code)?;
        let mut extensions = hal.required_device_extensions(desc.required_features);
        for name in copy_names(count, names) {
            if !extensions.contains(&name) {
                extensions.push(name);
            }
        }

        let mut wanted = hal.physical_device_features(&extensions, desc.required_features);
        let core = wanted.get_core();
        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(0)
            .queue_priorities(&[1.0])];
        let pointers: Vec<_> = extensions.iter().map(|n| n.as_ptr()).collect();
        let mut info = wanted.add_to_device_create(
            vk::DeviceCreateInfo::default()
                .queue_create_infos(&queues)
                .enabled_extension_names(&pointers),
        );
        // 库会就地补上它要的特性，但不接受 `enabled_features`，改用可写的那种结构。
        let mut all = vk::PhysicalDeviceFeatures2::default().features(core);
        all.p_next = info.p_next.cast_mut();
        let mut chain = (&raw mut all).cast();
        let code = (api.device_features)(instance.handle(), physical, &mut chain);
        check("查询设备特性", code)?;
        info.p_enabled_features = std::ptr::null();
        info.p_next = chain;

        let raw = instance
            .create_device(physical, &info, None)
            .map_err(|e| format!("按 XeSS-SR 的要求创建设备失败：{e}"))?;
        let opened = hal
            .device_from_raw(
                raw,
                None,
                &extensions,
                desc.required_features,
                &desc.required_limits,
                &desc.memory_hints,
                0,
                0,
            )
            .map_err(|e| e.to_string())?;
        adapter
            .create_device_from_hal::<Vulkan>(opened, desc)
            .map_err(|e| e.to_string())
    }
}
