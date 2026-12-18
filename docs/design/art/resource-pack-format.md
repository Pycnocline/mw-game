# 材质包格式 v1

**状态**　提案，待维护者确认。关联任务 #51。默认包位于 `assets/packs/default/`，由 `tools/gen_default_pack.py` 生成，`tools/check_pack.py` 校验。

## 要点

- 一个材质包是一个目录，运行时读取。内置的默认包和玩家自制包走同一条加载路径，没有特权。
- 方块用**字符串名称**引用，名称与体素核心的方块注册表一致（如 `base:stone`）。包里没有数字编号，编号和方块属性（碰撞、遮挡）仍由注册表负责。注册表里的纹理槽位只是未启用包时的后备值，启用包后以包的 `blocks.json` 为准。
- 材质包**只含数据**：图片和 JSON。v1 不允许自带着色器代码或脚本。

## 目录

```
<pack>/
  pack.json            清单，必需
  blocks.json          方块名称 → 模型与贴图
  environment.json     光照氛围数据，可选
  textures/block/*.png 方块贴图，宽度 = tile_size
  textures/block/*.anim.json  动画元数据，可选
  textures/item/*.png  物品图标，宽度 = tile_size
  colormaps/grass.png, foliage.png   32×32 色图，可选
```

## pack.json

| 字段 | 说明 |
| --- | --- |
| `format_version` | 整数，当前为 1。加载器遇到更高版本应拒绝并提示 |
| `id` / `name` / `version` | 包标识、显示名、版本 |
| `tile_size` | 16、32、64 或 128 |
| `authors` / `license` / `description` | 署名与许可 |

## blocks.json

`{"blocks": {"base:stone": {...}}}`。每项：

- `model`：`faces` 或 `connector`。
- `render`：`opaque`（默认）、`cutout`（透明像素直接丢弃）、`translucent`。
- `animation`：动画贴图名，需有同名 `.anim.json`（`frames`、`frame_ticks`），贴图为纵向条带，高度 = `frames × tile_size`。
- `light`：`{"level": 0-15, "color": "#rrggbb"}`，发光等级与颜色。

`faces` 的 `faces` 表的键：`all`、`side`（四个水平面）、`up`、`down`、`north`、`south`、`east`、`west`、`front`。`front` 随方块朝向旋转，其余水平面取 `side`。具体面优先于 `side`，`side` 优先于 `all`。值可以是贴图名，或对象：

```json
{"texture": "dirt", "overlay": "grass_side_overlay", "overlay_tint": "grass", "tint": "grass"}
```

`tint` 乘以色图 `grass`、`foliage` 或 `water`；`overlay` 在底图上再叠一层（用于草边）。

`connector` 用于电缆和运输管：`core`（中心立方）、`arm`（向相邻连接伸出的臂）、`radius_px`（截面半边长，像素）。臂贴图横向绘制，渲染器按方向旋转。连接状态来自游戏数据，不由包决定。

## 色图

32×32，横轴从冷到热，纵轴从干到湿，取样点由群系的温度和湿度（各 0 到 1）决定。群系数值由世界生成线程提供。

## environment.json

纯数据的氛围：天空色（白天、傍晚、夜）、太阳与月光色、环境光、雾、方块光源色、阴影偏色、环境遮蔽强度、反差与饱和度。渲染器读取后驱动光照，缺省项用内置默认值。

## 叠加与后备

玩家可同时启用多个包，后面的包覆盖前面的：同名方块条目整体覆盖，同名贴图覆盖，缺的项落到下一个包，最后落到内置默认包。仍缺失时渲染器用高对比的洋红黑格作为显眼的错误贴图并记录日志。包只在加载时读取，更换包需要重建图集，不影响世界存档和模拟。

## 图集

渲染器在加载时把所有用到的贴图打包成图集，贴图间留边距并复制边缘像素以防采样溢色，使用最近邻采样。动画帧按 `frame_ticks` 在着色器内选帧。

## 校验

`python3 -B tools/check_pack.py [目录]` 检查：清单字段、方块名称格式、贴图存在且宽度等于 `tile_size`、动画帧数与条带一致、色图尺寸、环境颜色格式。

## 光影包与材质包

- **材质包**（本文）：图片、方块模型、色图和氛围参数，v1 即可使用。
- **光影包**：真正替换着色器的包，属于渲染器自身的能力，需要渲染线程确定后端后另行立项。它需要沙箱和性能预算，所以 v1 不开放。在此之前，`environment.json` 已能调出多数氛围差异，光影包将来作为 `shaders/` 目录加入，格式版本升到 2。

## 范围外

运行时加载、图集打包和热重载（渲染线程）；声音包；物品模型的三维形态。
