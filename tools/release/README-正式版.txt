MW 正式版

更新：请整包解压到新的空文件夹，不要只换 exe。新程序配旧的 assets 文件夹会缺画面；存档在别处，不受影响。
启动：直接运行解压目录里的 mw-game，进入标题菜单，选“新建世界”或“继续游戏”。
  Windows：双击 mw-game.exe。
  Linux：./mw-game（需要可用的 Vulkan 显卡驱动）
  macOS（仅 Apple 芯片，不支持 Intel 机型，未签名未公证）：
    1. 解压后，在 mw-game 上按住 Control 点击（或右键）选择“打开”，在弹窗里再点“打开”。
    2. 如果提示“无法验证开发者”，到 系统设置 → 隐私与安全性，下拉找到被拦截的项目，点“仍要打开”。
    3. 也可在终端运行：xattr -dr com.apple.quarantine <解压目录>，然后运行 ./mw-game。
  画面异常或打不开可在启动命令后加 --compat；想要高画质加 --high。

开发者探针与 AI 调试：用 mw-game --probe 启动（或在设置里打开“开发者探针”，重启生效），
游戏里按 F6 看帧时间曲线、分段耗时、线程 CPU、GPU 耗时和硬件信息。让 AI 动态分析：
把同目录的 mw-mcp（Windows 为 mw-mcp.exe）登记为 MCP 服务，配置示例和工具清单见“开发者工具说明.md”。

独立服务端：同目录附带 mw-network（Windows 为 mw-network.exe）。
  联机开服：直接运行它（或双击）会在旁边建一个新世界开服；要开已有的单机世界，运行 mw-network host <世界目录> [--invite 邀请码] [--admin 账号名]，
  朋友在标题页联机页填你的地址（端口默认 28080）、账号和密码，第一次点“注册”。
  快速自检：mw-network init-demo <目录> 生成最小演示存档与自签证书；
    使用 live 子命令并指定 --stop-file <停机标记路径> 可优雅停机并在安全边界落盘。
  运行日志写入 MW_LOG_DIR/logs/server.log（客户端为存档目录 logs/game.log），
  崩溃报告原子写入对应 crashes/ 目录并对用户主目录脱敏为 <HOME>。

材质包在 assets/packs：default 是经典版，modern 是现代版，在设置的画质页切换，可直接修改；MW_PACK 环境变量可指向别的材质包。
存档目录默认在用户数据目录下的 mw-game，MW_SAVE_DIR 可改。不同正式版之间的存档兼容情况见该版本的发版说明。
具体版本见 BUILD.txt 和游戏窗口标题。反馈问题时请附上版本号。
操作说明见 client/README.md（仓库内）。
