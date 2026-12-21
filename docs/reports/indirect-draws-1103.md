# #1103 · DX12 间接多绘与画面对照

区块网格共用一张原点表。每条索引绘制命令的 `first_instance` 选中该区块的原点，着色器通过 `instance_index` 读取。丢失起始实例号会使不同区块重叠。#1077 因此在旧版 DX12 上逐条绘制。

## 升级依据

核对了依赖的发布说明、发布包源码与[客户端锁文件](../../client/Cargo.lock)。

| 版本 | 影响 |
| --- | --- |
| `wgpu-hal 24.0.4` | `src/dx12/command.rs` 的间接绘制固定用 `prepare_draw(0, 0)`。 |
| `wgpu 26.0.0` | 发布说明记录修复 DX12 间接绘制的顶点和实例索引。对比 `wgpu-core 25.0.2` 和 `26.0.1`，后者在间接校验中写入 DX12 专用常量。 |
| `wgpu 29.0.2` | 又修正 DX12 多条间接绘制在调试构建里的步幅断言。源命令和带额外常量的目标命令步幅不同。 |
| `wgpu 29.0.4` | 本次采用的补丁版本。`wgpu-core/src/indirect_validation/draw.rs` 区分两种步幅，`wgpu-hal/src/dx12/{device,command}.rs` 为绘制准备并执行含根常量的命令签名。 |

客户端仍写标准的 20 字节 `DrawIndexedIndirectArgs`。后端负责扩展命令，着色器包、绑定、顶点格式、场景帧、运行框架与存档都不变。同步升级 `egui-wgpu`、`egui` 和 `egui-winit` 到 0.34.3，适配设备、渲染管线、读回、界面输入与纹理接口。发布包清单中 `wgpu` 要求 Rust 1.87，界面依赖要求 1.92，故[客户端单独固定 1.92.0](../../client/rust-toolchain.toml)。[离线结构检查](../../tools/check_structure.py)留在根目录，用原工具链按清单路径读取元数据，避免下载客户端工具链。

首次交叉检查发现 `gpu-allocator 0.28.0` 复用了输入库依赖的 `windows 0.58.0`，与 `wgpu-hal` 的 DX12 设备类型不兼容。锁文件现在让图形分配器和后端共用 `windows 0.62.2`，不动输入与声音的版本。[离线回归](../../tools/test_graphics_lock.py)从图形包沿依赖边核对两方，防止更新锁时再次分叉。

## 开启与回退

- [设备初始化](../../client/graphics/src/device.rs)在调试和发布构建都开启 `VALIDATION_INDIRECT_CALL`。按 `wgpu-core/src/device/resource.rs` 的前置条件，适配器需有间接执行、计算着色器和每阶段至少两个存储缓冲槽，设备还须启用 `INDIRECT_FIRST_INSTANCE`。条数由 CPU 给出，无需从缓冲读取条数的可选特性。
- 三种后端共用[能力判定](../../client/graphics/src/device_select.rs)。条件不满足或设置了 `MW_NO_MDI` 时，重启后按原顺序逐条绘制，不创建、上传间接命令缓冲。移除该环境变量并重启可恢复自动选择。阴影和主通道使用同一选择。
- Windows 默认优先 Vulkan，`--compat` 强制 DX12 并关闭多重采样。切换绘制方式时保持这个参数不变。若需要退回旧依赖，使用升级前的完整客户端与配套锁文件，保留世界文件。

## 相同设备对照

按[决策 0003](../decisions/0003-native-client.md)固定运行框架，只切换图形调用。使用[固定场景](../../client/graphics/examples/voxel_shot/main.rs)，960×540、时间 0.42、相同镜头和默认材质，基础与高画质各启两个新进程，先多绘再逐条回退。每次冷启动取一帧，不做帧耗时或显存收益推断。

1. 在升级前的主干（`9b79ff0`，合入 #1148）另建工作目录，清除 `MW_PACK`，进入 `client`。运行 `cargo build --locked -p mw-graphics --example voxel_shot`。旧示例没有兼容参数，采集 DX12 基线时先只把示例里 `Renderer::offscreen([960, 540], false)` 的末参改为 `true`，再构建。核对日志中的设备、后端、驱动与多重采样。
2. 用旧版示例分别执行 `voxel_shot before/vulkan-base.png 0.42 base` 与 `voxel_shot before/vulkan-high.png 0.42 high`。先建立目录，按平台把文件名前缀替换成 `vulkan`、`dx12` 或 `metal`，保存到同一基线目录。
3. 在新版 `client` 目录构建同一示例，按当前平台执行下方对应一行。将 `before` 指向旧版基线目录。去掉 `--before before` 可只测新版两条路径。

```sh
cargo build --locked -p mw-graphics --example voxel_shot
python3 -B ../tools/check_voxel_mdi.py target/debug/examples/voxel_shot vulkan after --before before
python -B ../tools/check_voxel_mdi.py target/debug/examples/voxel_shot.exe dx12 after --before before
python3 -B ../tools/check_voxel_mdi.py target/debug/examples/voxel_shot metal after --before before
```

[对照脚本](../../tools/check_voxel_mdi.py)对 DX12 自动传 `--compat`。逐项检查实际后端、多绘开关、可见区块、页数、主通道调用、阴影开关和 PNG 字节。固定场景不透明和半透明各用一页，各有一次多绘提交。统计的是图形接口的调用，底层可能再拆分，例如 Metal 后端会按条编码。

## 实测范围

| 设备与路径 | 基础画质 | 高画质 |
| --- | --- | --- |
| 软件 Vulkan，llvmpipe，Mesa 25.0.7，LLVM 19.1.7，4 倍采样 | 18 区块、2 页，主通道逐条 18 次，多绘 2 次，阴影 0 次 | 同样 18 次降到 2 次，另有 1 次阴影重绘 |
| DX12 兼容模式 | 待设备复验 | 待设备复验 |
| Metal | 待设备复验 | 待设备复验 |

软件 Vulkan 上，两档各自的旧版、新版多绘和新版逐条 PNG 逐字节相同。下列 SHA256 仅用于复核本次设备上的结果。其他设备需各自采集升级前的基线。

- 基础画质 `7e69a4b4731edcdd135f9c21d1a73e7548f2d89f429ae118fa11e1b23a8d0419`
- 高画质 `b55b69948784d463faad5d836d925c956ee2a92133624ba03d760097ba951755`
