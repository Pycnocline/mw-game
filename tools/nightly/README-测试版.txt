MW 滚动测试版（每日自动构建，可能不稳定）

启动：
  Windows：双击 start-voxel.bat 进入体素世界（推荐）；start-workshop.bat 进入海岬工场。
  Linux：./start-voxel.sh（需要可用的 Vulkan 显卡驱动）
  macOS（Apple 芯片和 Intel 通用，未签名未公证）：
    1. 解压后，在 start-voxel.command 上按住 Control 点击（或右键）选择“打开”，在弹窗里再点“打开”。
    2. 如果提示“无法验证开发者”，到 系统设置 → 隐私与安全性，下拉找到被拦截的项目，点“仍要打开”。
    3. 也可在终端运行：xattr -dr com.apple.quarantine <解压目录>，然后双击 .command 文件。
    start-workshop.command 进入海岬工场。
  画面异常或打不开可在启动命令后加 --compat；想要高画质加 --high。

材质包在 assets/packs/default，可直接修改；MW_PACK 环境变量可指向别的材质包。
存档目录默认在用户数据目录下的 mw-game，MW_SAVE_DIR 可改。测试版之间存档不保证兼容。
具体版本见 BUILD.txt 和游戏窗口标题。反馈问题时请附上版本号。
操作说明见 client/README.md（仓库内）。
