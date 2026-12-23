<p align="center">
  <img src="assets/readme/banner.svg" alt="mw-game" width="100%">
</p>

<p align="center">
  <b>用 Rust 写的第一人称体素沙盒底座，工业工厂是建在它上面的第一个大型玩法包。</b><br>
  本机单人 · 远程联机 · 原生桌面 · 相同输入得到相同的工厂状态
</p>

<p align="center">
  <a href="client/README.md">桌面试玩</a> ·
  <a href="ROADMAP.md">开发路线</a> ·
  <a href="ARCHITECTURE.md">运行架构</a> ·
  <a href="VISION.md">愿景</a> ·
  <a href="docs/overview/README.md">模块总览</a> ·
  <a href="CONTRIBUTING.md">参与贡献</a>
</p>

<p align="center">
  <img src="assets/readme/hero-headland.jpg" alt="落日海岬与海蚀柱，海面映着夕阳与云层，近处山坡开满野花" width="100%">
</p>

## 画面

<table>
  <tr>
    <td width="50%"><img src="assets/readme/star-forge.jpg" alt="暮色中的熔星炉巨构与贯穿天地的等离子光束"><br><sub>熔星炉</sub></td>
    <td width="50%"><img src="assets/readme/garden-ring.jpg" alt="大环内侧向上弯曲的石砖路、路灯与树木"><br><sub>轨道大环</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/readme/nuclear-station.jpg" alt="核电站厂区：两座反应堆厂房、长条汽机房与升压站"><br><sub>整座核电站</sub></td>
    <td width="50%"><img src="assets/readme/sky-platform.jpg" alt="夕阳云海前由钢架高塔托起的空中平台"><br><sub>空中平台</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/readme/car-campus.jpg" alt="汽车厂区：长条车间、圆形立体车库、烟囱与停车场"><br><sub>汽车厂区</sub></td>
    <td width="50%"><img src="assets/readme/car-line.jpg" alt="总装车间内两条产线上的整车与灯带"><br><sub>总装线</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/readme/refinery.jpg" alt="夕阳下的炼化装置、塔器与管廊"><br><sub>炼化厂区</sub></td>
    <td width="50%"><img src="assets/readme/steelworks-yard.jpg" alt="钢铁厂区的高炉、斜桥与红色厂房"><br><sub>钢铁厂区</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/readme/steelworks-hall.jpg" alt="轧机厂房内的加热炉、轧机与运输小车"><br><sub>轧机厂房</sub></td>
    <td width="50%"><img src="assets/readme/vehicles.jpg" alt="草地上方块拼成的小车与红色飞艇"><br><sub>方块拼的车和飞艇</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/readme/lamp-room.jpg" alt="火把照亮的木屋门口与门外晚霞"><br><sub>火把与间接光</sub></td>
    <td width="50%"><img src="assets/readme/misty-river.jpg" alt="晨雾中泛光的河面、小屋与远山"><br><sub>晨雾河岸</sub></td>
  </tr>
</table>

<sub>客户端实机画面，最高档光影，无界面。</sub>

## 有什么

- **方块沙盒**：建世界、拆建、合成、熔炉、生存（饱食与工具等级）与创造、多维度、生物与战斗、天气、领地。
- **工业与自动化**：多方块厂房和整座厂区（钢铁、硅、炼化、电池、汽车、核电），按图纸一键搭建；电网、物流、库网（可网页下单）、农牧、魔法、终局。
- **载具与巨构**：方块拼车、船、飞艇、飞机；熔星炉、轨道大环；TNT 连锁爆炸；俯视指挥台。
- **画面**：自研光影、光追全局光照、云海远景、水面与冰、自研超分，可选 XeSS-SR 与 MetalFX。
- **联机**：账号密码登录，独立服务端，自动开端口（没有公网 IP 可架中继），QUIC / TCP 可选。
- **功能试玩**：标题菜单左下角，22 个现成场景。

## 开始

到仓库 Releases 的 `nightly` 预发布下载（Windows x64、Linux x64、macOS Apple 芯片），整包解压到新的空文件夹，运行 `mw-game`。开服下载 `mw-server` 包，说明在包里。

从源码运行（Rust 1.92.0）：

```bash
cd client
cargo run --release --locked -p mw-desktop --bin mw-game
```

按键和启动参数见[桌面指南](client/README.md)。安卓版在做（[决策 0010](docs/decisions/0010-phone-entry.md)）。

## 设计

- 底座优先，工厂等内容是玩法包（[决策 0007](docs/decisions/0007-platform-and-dlc.md)），经 `mw-packs` 接入。
- 单机与联机共用一套规则；服务端不需要图形设备。
- 工业模拟只认游戏时间：相同输入，结果一致。
- 依赖单向，手写源文件不超过 300 行、24 KiB，CI 检查。

[文档](docs/README.md) · [致谢与独立声明](CREDITS.md)
