# 海岬工场 · 桌面试玩 0.2

进入工场时，第一笔 10,000 件的精密齿轮订单已经完成 3,000 件。先试试拆掉准星前的运输管，观察订单怎么变，再把货送到仓库。游戏在本机单人运行，无需联网或另开服务。

## 打开游戏

在发版或手动启动的“桌面试玩”构建中下载对应的压缩包并解压。

| 系统与架构 | 下载项 | 启动 |
| --- | --- | --- |
| Windows x64 | `mw-windows-x64` | 双击 `mw-desktop.exe` |
| macOS arm64 | `mw-macos-arm64` | 继续解压里面的 `mw-macos-arm64.zip`，打开 `MW.app` |

每日滚动测试版（体素世界，含材质包）见仓库 Releases 里的 `nightly` 预发布，解压后运行 `start-voxel.bat`。

这是开发预览包。前者未签名，后者只做本地签名，未经公证，系统可能提示风险或拦截。请核对来源，保留系统安全设置。也可按下文从源码构建。界面使用系统中文字体，缺字时可用环境变量 `MW_FONT` 指定本机中文字体文件。

## 试完一笔订单

1. 点击画面接管鼠标。保持起始方向，按住左键拆管。按 O 打开订单台，检查断线提示和在途数量。已到达装配端的材料仍能继续消耗。
2. 按 Esc 回到工场，按 Z 撤销拆除。按 G 断电，再按 G 复电。订单台能查看两台机器的进度和剩余游戏时间。
3. 按 T 调到 60 倍生产速度。打开订单台，等待交付、领取成品。原料不够时补料，仓库满时先取货。可继续下单或取消未开工部分。
4. 按 K 保存，再从 Esc 菜单新建空白工场。横向放置发电机、电缆、冲压机、两格运输管、装配机、两格运输管和仓库。在后排用电缆把现有电缆接到装配机旁，按 O 下单。

| 操作 | 按键 |
| --- | --- |
| 移动、转向、跳跃 | W A S D、鼠标、空格 |
| 加速、潜行防坠 | Ctrl、Shift（潜行时视点降低） |
| 切换飞行、上升、下降 | F、空格、Shift |
| 选材料、拆除、放置、撤销上次编辑 | 数字 1 至 8 或滚轮、按住左键、按住右键、Z |
| 回到起点、帮助、菜单或返回 | R、H、Esc |
| 订单台、总电源、暂停生产、切换生产倍率 | O 或 E、G、P、T |

线缆和运输管瞬间拆除，其他方块按住左键逐渐出现裂纹后拆开，机器约 0.8 秒、岩石约 1 秒。按住右键约每 0.2 秒连续放置。

订单台保持生产。菜单、帮助或窗口失焦时暂停。倍率只影响工业时间，依次为 1、5、20、60 倍，默认 5 倍。关闭后不补算。仅有一个手动存档槽，保存会覆盖前次进度，关闭窗口不会自动保存。重新启动后从 Esc 菜单读取。存档包含方块、位置、视角、飞行、电源和工厂进度，读档时重算连接、清空撤销记录并恢复默认倍率。

| 系统 | 存档 |
| --- | --- |
| Windows | `%LOCALAPPDATA%\mw-game\workshop.json` |
| macOS | `~/Library/Application Support/mw-game/workshop.json` |

可用 `MW_SAVE_DIR` 改变存档目录。桌面存档采用独立格式。当前可编辑区为 20 × 17 格，高 14 层，四种设备各一台，建造材料不限。远景只作展示。暂未提供无限探索、多人联机或移动端操作。

## 从源码启动

安装 Rust 1.85.1 和本机链接工具。在仓库的 `client` 目录执行以下命令。

```bash
cargo run --release --locked -p mw-desktop
```

开发检查也在同一目录运行。前四项不需要图形设备，最后两项需要可用的图形驱动。

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo run --locked -p mw-desktop -- --smoke
cargo run --locked -p mw-desktop -- --snapshot workshop.png
cargo run --locked -p mw-desktop -- --snapshot-orders orders.png
cargo run --locked -p mw-desktop -- --snapshot-ui ui.png
```

`--smoke` 核对断电、存读档、复电、交货和取货，不写玩家存档。加 `--serial` 串行生成初始场景。默认在 Windows 优先选 Vulkan，无法创建设备时尝试 DX12，在 macOS 使用 Metal。加 `--compat` 关闭多重采样，并在 Windows 只用 DX12。两种参数可分别使用，均需重启。
