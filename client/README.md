# mw-game · 桌面试玩

mw-game 是第一人称体素工业沙盒，本机单人运行，无需联网。下载每日滚动测试版：在仓库 Releases 里打开 `nightly` 预发布，选对应系统的压缩包，解压后直接运行里面的 `mw-game`，进入标题菜单（新建世界、继续游戏、设置、退出）。

| 系统 | 压缩包 | 启动 |
| --- | --- | --- |
| Windows x64 | `mw-nightly-windows-x64.zip` | 双击 `mw-game.exe` |
| Linux x64 | `mw-nightly-linux-x64.tar.gz` | `./mw-game`（要声音需系统有 ALSA 库 `libasound2`） |
| macOS（Apple 芯片） | `mw-nightly-macos-arm64.zip` | 在 `mw-game` 上按住 Control 点击选“打开”，被拦截时到“隐私与安全性”里放行 |

测试版没有开发者签名，系统可能提示风险，请核对来源。界面使用系统中文字体，缺字时用环境变量 `MW_FONT` 指定中文字体文件。

## 操作

| 操作 | 按键 |
| --- | --- |
| 移动、转向、跳跃 | W A S D、鼠标、空格 |
| 加速、潜行 | Ctrl、Shift |
| 拆除、放置 | 按住左键、右键 |
| 背包与界面 | E，Esc 关闭 |
| 疾跑 | 按一下 Ctrl 或双击 W，停止前进后结束 |
| 创造飞行 | 创造模式下双击空格开关；空格上升、Shift 下降、Ctrl 加速。四周空旷时自动提速（最高约 100 格/秒），靠近方块减速；按住 X 弹出速度条，左右移鼠标或滚轮选“自动”或 2 到 200 格/秒（记住，Ctrl 再加倍）；按住 Z 朝准星冲刺，到表面前停住 |
| 聊天与命令 | T 或 Enter 打开聊天，/ 直接输入命令；Tab 补全，↑↓ 翻历史，Esc 关闭 |
| 指挥台（单机） | 右键指挥台进入俯视视角：WASD 平移、滚轮缩放、Q/E 旋转、V 正俯视、左键拖框标记区域、退格撤销、Esc 离开。旁边放工程仓后：X 下挖、F 用手持方块加高、G 整平到起拖高度、减号/等号调层数、C 撤销任务。镜头最远可移到指挥台外 512 格，视距之外的地方跟着镜头加载。走开后还有活的区块保持加载（最多 96 个，K 键开关） |
| 分层切开（指挥视角） | `[` 降低切面、`]` 升高、`\` 复原；下命令时按看得见的那一层算 |
| 一键搭建（单机创造） | 空手右键没搭完的多方块控制器，清单上点“一键搭建”，分帧铺上缺的方块 |
| 派飞行机搭建（单机生存） | 控制器 8 格内放工程仓；同一按钮让飞行机每趟运 64 格，材料从工程仓、它 8 格内的箱子、以及 8 格内库网终端所在的网络取；缺料时暂停并提示；C 撤销 |
| 地图 | 右上角小地图；M 打开全屏地图（拖动平移、滚轮缩放、右键加路标、左键点停靠点传送、空格回到自己） |
| HUD | F1 隐藏全部，F3 调试信息，C 切换生存与创造 |

常用命令：`/help`、`/gamemode creative`、`/tp ~ ~10 ~`、`/tp spawn`、`/sethome`、`/home`、`/time set noon`、`/give 物品 数量`、`/fly`、`/speed 2`、`/pos`、`/waypoint add 名字`、`/map`、`/cheats on`（生存模式也能用 /give、/clear 和飞行）。区域体素雕刻（需创造模式或开启作弊）：`//` 或 `/edit`（别名 `/e`），如 `//pos1`、`//pos2`、`//set`、`//replace`、`//walls`、`//copy`、`//rotate`、`//paste`、`//sphere`、`//cyl`、`//pyramid`、`//smooth`、`//drain`、`//undo`、`//redo`、`//wand`、`//brush`（`//help` 查看全部子命令）。`/help` 列出全部。

存档默认在用户数据目录的 `mw-game/voxel-world`，`MW_SAVE_DIR` 可改目录，设了 `MW_NO_SAVE` 则不存档。材质包默认读 `assets/packs/default`，`MW_PACK` 可指向别的材质包。`MW_SEED` 指定世界种子。

## 功能试玩

标题菜单左下角的“功能试玩”列出布置好的场景：载具、炸药、指挥台、熔星炉、核电站和五处光影景观。点一项就现搭一份独立存档并进入，左上角写着先做什么；每次进入都是全新的，不进世界列表，也不动正式存档。光影景观按最高档光影打开、站在验收机位上，开不了最高档时左上角会说明。

试玩页先选类别再选场景。加场景在 `trials/src/list/` 里它所属类别的文件加一项，并在两份语言包里补 `ui.trial.<标识>.name|desc|hint`；新类别另在 `trials/src/list.rs` 的 `GROUPS` 加一行，补 `ui.trial.group.<标识>.name|desc`。

## 从源码启动

安装 Rust 1.92.0 和本机链接工具，在 `client` 目录运行下方命令。使用 rustup 时，[工具链配置](rust-toolchain.toml)会自动选择客户端版本。

```bash
cargo run --release --locked -p mw-desktop --bin mw-game
```

可选参数：`--compat` 关闭多重采样并在 Windows 只用 DX12，`--low`、`--high` 开局用低档、高档光影（也可在设置的画面页里切换并保存），画面页的“渲染比例”降低场景分辨率换帧数（拉到最右是“自动”：最高档光影且窗口超过 600 万像素时用 67% 加超分；高档和最高档在显卡每帧持续超过 12 毫秒时也降到 67%，其余 100%），“超分”用多帧信息补回细节，比例低于 100% 时默认打开（用不了时自动改用普通放大）。“超分方式”可选“自研”（默认）和“通用”，游戏里切换立即生效：通用的需要 Vulkan，或 macOS 13 及以上（已支持系统 MetalFX 时域/空间超分与锐化，并在真机验证通过），用不了时自动改用自研的；自研的按方块世界定制，静止画面更清楚，界面始终清晰。Windows 上用 Vulkan 时可另选 XeSS-SR：把厂商官方发布包里的 `libxess.dll` 放到游戏程序旁边（需要较新的 VC++ 运行库），重开游戏后“超分方式”里会多出 XeSS-SR，选好再重启一次生效；显卡或驱动不支持时自动改用通用超分并提示，选用它时“超分锐化”不起作用。macOS 26 及以上开启插帧时，可额外设置 `MW_METALFX_FRAMEGEN=1` 选用系统原生 MetalFX 帧插值（默认保持低延迟外推）。`--snapshot out.png` 离屏截图（需要图形驱动）。

原生 Metal 并行后端（仅 macOS，实验性选装）：默认后端始终为 `wgpu`；通过 `--backend=metal` 或环境变量 `MW_BACKEND=metal` 可显式启用独立的 `mw-metal` 原生 Metal/MetalFX 后端（支持 `--smoke` 硬件冒烟、`--snapshot out.png` 离屏截图与交互式 MetalFX 预览窗口）。完整玩法与着色器包仍由默认 `wgpu` 后端提供，去掉 `--backend=metal` 与 `MW_BACKEND` 重启即可回退。

图形设备支持时按页间接多绘。设置环境变量 `MW_NO_MDI=1` 后重启可退回逐条绘制，详见[画面对照](../docs/reports/indirect-draws-1103.md)。

设置环境变量 `MW_LOCAL_HOST=1` 后，新建的世界改由本进程里的权威服务运行，本机客户端连上去玩，和联机是同一套规则（开发中，默认不用）。开着时打开旧单机的世界会先复制一份再进，每次都是新副本，副本里角色从头开始，原来的不动；要接着玩就在列表里打开那个副本。作弊开关和旧单机一样，关着时用 `/cheats on` 打开，会记在世界里。交给过本地宿主的世界以后都由它打开，和开关无关。

开发检查在同一目录运行，`--smoke` 不需要图形设备：

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo run --locked -p mw-desktop -- --smoke
```
