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
  textures/gui/*.png   界面皮肤，可选
  gui.json             界面元素的九宫格切边、缩放与配色，可选
  font/<name>.png, <name>.json   位图字体，可选
```

## pack.json

| 字段 | 说明 |
| --- | --- |
| `format_version` | 整数，当前为 1。加载器遇到更高版本应拒绝并提示 |
| `id` / `name` / `version` | 包标识、显示名、版本 |
| `tile_size` | 16、32、64 或 128。同一包内全部方块和物品贴图宽度都等于它 |
| `ui_theme` | 可选。`classic`（缺省）或 `modern`，声明本包配套的界面风格。界面颜色和边框只在界面模块里定义，明暗是玩家设置，不写进包 |
| `authors` / `license` / `description` | 署名与许可 |

## blocks.json

`{"blocks": {"base:stone": {...}}}`。每项：

- `model`：`faces` 或 `connector`。
- `render`：`opaque`（默认）、`cutout`（透明像素直接丢弃）、`translucent`。
- `animation`：动画贴图名，需有同名 `.anim.json`（`frames`、`frame_ticks`），贴图为纵向条带，高度 = `frames × tile_size`。
- `light`：`{"level": 0-15, "color": "#rrggbb"}`，发光等级与颜色。机器的默认值是工作时的发光；停机时是否熄灭由游戏数据决定。默认包里电力琥珀、加工青色、存储紫色，与屏幕颜色一致。

`faces` 的 `faces` 表的键：`all`、`side`（四个水平面）、`up`、`down`、`north`、`south`、`east`、`west`、`front`。`front` 随方块朝向旋转，其余水平面取 `side`。具体面优先于 `side`，`side` 优先于 `all`。值可以是贴图名，或对象：

```json
{"texture": "dirt", "overlay": "grass_side_overlay", "overlay_tint": "grass", "tint": "grass"}
```

`tint` 乘以色图 `grass`、`foliage` 或 `water`；`overlay` 在底图上再叠一层（用于草边）。

`connector` 用于电缆和运输管：`core`（中心立方）、`arm`（向相邻连接伸出的臂）、`radius_px`（截面半边长，像素）。臂贴图横向绘制，渲染器按方向旋转。连接状态来自游戏数据，不由包决定。

### 三维部件（`parts`，可选）

任何方块都可以在原有 `model` 之外再带一个 `parts` 字段，给出真正的三维几何；不认识 `parts` 的加载器照常使用 `model`，二维外观就是回退。

多盒模型可在与 `parts` 同级的位置用 `"feature": "factory"` 或 `"feature": "vault"` 标注所属玩法包。只在该包未启用且方块未注册时跳过缺失告警。未标注、标识未知或包已启用时，未注册的模型仍会告警。已注册的方块始终应用模型。

- 单位是 1/16 方块，加载时按贴图边长缩放，与分辨率无关。坐标 0 到 16，必须是 0.5 的整数倍（世界按 1/32 方块存储盒子），`from` 各分量必须小于 `to`。
- 盒子：`{"from":[x,y,z],"to":[x,y,z],"faces":{...}}`，`faces` 的键与 `faces` 模型相同，值是方块贴图名。面的纹理区域取盒子在该面上的投影，不支持逐面 UV 旋转。
- 分组：连接器（线缆、管道）用 `core`（始终在方块中心）和 `arm`（沿 +X、从核心边缘到方块面，渲染器为每个相连方向旋转一份）；机器用 `boxes`，朝北绘制，`front` 随朝向旋转。展开后的上限：`core` 32、每个方向的 `arm` 8、`boxes` 32。超限是载入错误，指出方块名，不会静默截断。
- 模板：几何写在 `models/templates.json`（`{"format":1,"templates":{名称:{"params":[参数名],"core"/"arm"/"boxes":[...]}}}`），方块只写 `"parts":{"template":名称,"params":{...}}`。模板里的数值可以是字面量、`{"param":p}` 或 `{"param":p,"add":n}`（参数加字面量），面的贴图名可以是字面量或 `{"param":p}`。没有其他运算：需要 `8-r` 这类值就把它作为参数给出。展开结果只由模板和参数决定，加载器按（模板，参数）缓存，贴图边长不进键。盒子数量由模板固定，所以不同的环箍数是不同的模板。
- 默认包：三个线缆管道模板（环箍数 1 到 3）供 24 种 t0 到 t7 用；档位通过轨道粗细、内芯大小、环箍数量、环箍颜色和环箍上的二进制刻度区分。机器共用一个 `machine` 模板，只换三个贴图参数。升级插件等小物件仍是二维图标。

### 分组标签（`models/tags.json` 与 `tag_overlay`）

标签是方块实例上的状态（一个编号），不是方块；任意档位的线缆和管道都能带任意标签，不增加方块种类。标签的名字、图标序号、颜色序号由世界保存，资源包规定序号的含义。

- `models/tags.json`：`{"format":1,"icons":[图标贴图名...],"colors":["#rrggbb",...],"presets":[{"id","name","icon","color"}...]}`。图标是深色底上的白色图形，渲染时乘以标签颜色；颜色最多 256 个；`presets` 是可选的快速选择表，编号 1 到 65535 唯一，0 保留为“未标记”，没有标签或编号不在世界标签表里就不画叠层。默认包 32 个图标、16 种颜色、64 个预设。
- 文字不画在方块上，由准星提示和打标界面显示。
- 线缆和管道方块带可选的 `tag_overlay`，写法同 `parts`（模板加参数），模板声明 `reserved` 参数（默认包是 `icon`）。渲染器对带标签的实例，把 `icon` 换成该标签图标的贴图并乘以颜色，叠加画在核心上。
- 默认包的 `tag_plate` 模板是核心南北两面各一块 8×8 单位、0.5 厚的标牌，略宽于核心，展开后算进核心的盒子上限。

## 色图

32×32，横轴从冷到热，纵轴从干到湿，取样点由群系的温度和湿度（各 0 到 1）决定。群系数值由世界生成线程提供。

## environment.json

纯数据的氛围：天空色（白天、傍晚、夜）、太阳与月光色、环境光、雾、方块光源色、阴影偏色、环境遮蔽强度、反差与饱和度。渲染器读取后驱动光照，缺省项用内置默认值。

## 界面皮肤与字体

- `gui.json`：`scale` 是放大倍数（最近邻，高清包可小于 1，如 0.5）；`elements` 表的键为元素名，值含 `texture`（`textures/gui/` 下的图）和可选的 `slice`（上、右、下、左四个切边像素，用于九宫格拉伸）；`colors` 给文字、强调色等界面配色，界面代码以此替代写死的颜色。
- 默认包的元素：`panel`、`panel_inset`、`slot`（常态、悬停、选中）、`button`（常态、悬停、按下、禁用）、`bar_bg` 与四种填充条、`tab`、`tab_active`、`tooltip`、`crosshair`。
- 字体 json：`cell`（单元宽高）、`first`（起始码点）、`columns`、`rows`、`advance`（每个单元的前进宽度）、`line_height`、`baseline`、`tint`（图集白底，渲染时乘文字颜色）。默认字体覆盖 ASCII，其他字符回退到系统字体。

## 物品图标与模型

- 物品图标按物品键命名：`textures/item/<物品键>.png`，与物品表一致。缺图标的物品回退到同名方块贴图的等距小方块，再回退到错误贴图。
- `sway`：`cross` 模型的可选提示，`true` 表示渲染器可以让它随风摆动，不影响不认识它的加载器。
- `cross` 模型用于植物、火把：两个交叉的竖直面片，字段 `texture`，通常配 `"render": "cutout"`。

## 分层组合纹理

物品预计数十万种、贴图预计百万级，不能逐张手绘，也不能逐张存成 PNG。大批量的贴图由**形态模板 × 材料色带**组合出来，包里只存模板、材料表和配方。

- `materials.json`：`materials` 表，每种材料给一个基色 `color`，或直接给 5 个色阶的 `ramp`（暗到亮）。`groups` 表列出每个组包含哪些材料。
- **色带推导**（只给基色时）：5 个色阶依次是基色向 `#10141e` 混 72%、向 `#1c2540` 混 45%、基色本身、向 `#ffe6b4` 混 30%、向 `#fffaf0` 混 62%。混合用整数：`(a×(100−w) + b×w + 50) ÷ 100`，向下取整。所有实现按此得到相同字节。这条规则同时保证全部材料都带着“冷暗暖亮”的统一色相偏移。
- `templates/*.png`：索引模板。红色通道 0 到 4 选择色阶，透明度是遮罩。
- `compose.json`：`families` 表，每个族有 `kind`（item 或 block）、`name`（含 `{material}` 的命名规则）、`group` 和从下到上的 `layers`。图层要么是 `{"template": 模板名, "ramp": "material"}`（`ramp` 也可写某个材料名以固定用它的色带），要么是 `{"texture": 现成贴图路径}` 作为底图，按普通叠加合成。
- 例：`ingot_copper` = 锭模板 + 铜色带；`ore_overlay_tin` = 岩石底图 + 矿脉模板 + 锡色带；线缆与管道的各档外壳则由管体模板加档位叠层组合。
- 名称解析：渲染器请求 `item/ingot_copper` 时，先找同名 PNG，没有再按 `compose.json` 的命名规则反查族和材料，组合后缓存。物品图标进独立的图标图集，方块贴图进分页纹理数组，按需读取。
- 烘焙：`python3 -B tools/pack_compose.py <包目录> <输出目录>` 把全部组合结果写成 PNG，可供工具或旧渲染器使用。

规模估算：40 个形态模板 × 1,000 种材料就是 4 万张物品图，再乘 8 档外壳或 16 种叠层，轻松到几十万到百万，包体仍只有几十个模板加一张材料表。

## 叠加与后备

玩家可同时启用多个包，后面的包覆盖前面的：同名方块条目整体覆盖，同名贴图覆盖，缺的项落到下一个包，最后落到内置默认包。仍缺失时渲染器用高对比的洋红黑格作为显眼的错误贴图并记录日志。包只在加载时读取，更换包需要重建图集，不影响世界存档和模拟。

## 图集

渲染器在加载时把所有用到的贴图打包成图集，贴图间留边距并复制边缘像素以防采样溢色，使用最近邻采样。动画帧按 `frame_ticks` 在着色器内选帧。

## 校验

`python3 -B tools/check_pack.py [目录]` 检查：清单字段、材料表与组合配方、界面元素与切边、字体图集、方块名称格式、贴图存在且宽度等于 `tile_size`、动画帧数与条带一致、色图尺寸、环境颜色格式。

## 光影包与材质包

- **材质包**（本文）：图片、方块模型、色图和氛围参数，v1 即可使用。
- **光影包**：真正替换着色器的包，属于渲染器自身的能力，需要渲染线程确定后端后另行立项。它需要沙箱和性能预算，所以 v1 不开放。在此之前，`environment.json` 已能调出多数氛围差异，光影包将来作为 `shaders/` 目录加入，格式版本升到 2。

## 范围外

运行时加载、图集打包和热重载（渲染线程）；声音包；物品模型的三维形态。

## 地表装饰（默认包）

十字植物（`cross`，`cutout`）：草原 `tall_grass`、`grass_tuft`、`bloom_gold`、`bloom_blue`、`bloom_white`；森林 `fern`、`shroom_brown`、`shroom_red`、`bloom_violet`；针叶林 `needle_shrub`、`pine_sprout`、`shroom_pale`；冻原 `snow_tuft`、`ice_bloom`；湿地 `reed`、`cattail`、`bog_flower`；蒸汽林 `glow_fern`（光 5 级 `#66ffcc`）、`spore_bulb`（光 3 级 `#a6ff6a`）；灌丛与荒漠 `dry_bush`、`thorn_shrub`、`dry_tuft`、`cactus_flower`。实心方块：`cactus`（顶与侧不同）、`clay`、`deep_stone`、`ice`（`translucent`）。

### 物品图标清单（`models/icons.json`）

`{"format":1,"cell":边长,"icons":[{"key":"base:<物品>","texture":"item/<物品>"}...]}`。每件有图标的物品一条，按键名排序且键名唯一；`cell` 等于包的 `tile_size`，每张图标是 `textures/item/<物品>.png` 的正方形 RGBA。缺图标的物品不写条目，也不放空文件，由渲染器替换缺失贴图。图标键跨版本保持稳定，渲染器按键名映射图集槽位。图集打包（单独分页，不进方块贴图层）由渲染器负责，掉落物和手持物品都读同一张图集。校验器检查排序、唯一、文件存在和边长。
