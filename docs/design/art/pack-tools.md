# 材质包工具的模块边界

**状态**　已实现，关联任务 #175。供多人或多个工具并行开发时划分责任，每个模块可单独改写或交给别人。

## 分辨率

- 默认包是 16 像素。`python3 -B tools/gen_default_pack.py <目录> --size 32` 生成 32、64、128 像素的包，`pack.json` 的 `tile_size` 随之变化，`gui.json` 的 `scale` 相应缩小（32 像素为 1，64 像素为 0.5）。
- **原生绘制**（任意尺寸）：机器、线缆、管道。它们在 16 格“设计坐标”上画，由画布按目标尺寸光栅化：16 像素时是硬边像素，32 及以上用 4 倍超采样抗锯齿，并加上渐变和辉光。
- **整数放大回退**：地形、物品、界面、字体、模板仍是 16 像素原画，按整数倍最近邻放大。包在任何尺寸下都是完整的，逐项重画后会变得更清晰。迁移一个部件只需要改它自己的绘制模块，使其接收 `size` 参数并改用画布。

## 模块与允许的依赖

| 模块 | 职责 | 允许引用 |
| --- | --- | --- |
| `pack_palette` | 色带、确定性噪声、保存、整数放大 | 无 |
| `pack_canvas` | 设计坐标画布：矩形、线、多边形、渐变、辉光 | 无 |
| `pack_font` | 位图字体图集 | 无 |
| `pack_compose` | 材料色带推导与图层组合、批量烘焙 | 无 |
| `pack_terrain` | 地形、矿石、木材贴图 | palette |
| `pack_surface` | 外壳、玻璃屏、指示灯与高清收尾（拉丝、扫描线、反光） | palette、canvas |
| `pack_machines` | 机器正面图案（原生任意尺寸） | palette、surface |
| `pack_icon_kit` | 物品图标形体（锭、桶、镐、齿轮等，原生任意尺寸） | palette、canvas |
| `pack_tubes` | 线缆与管道八档（原生任意尺寸） | palette、canvas |
| `pack_gui` | 界面皮肤与 `gui.json` 内容（原生任意尺寸） | palette、canvas |
| `pack_templates` | 组合纹理的索引模板 | palette |
| `pack_iso` | 由方块贴图合成等距小方块图标 | palette |
| `pack_icons_survival` | 生存与背包物品图标 | palette、iso |
| `pack_surface_kinds` | 材质图的做法：岩石、砖缝、金属、灯、机器屏幕等 | palette |
| `pack_tech_surfaces` | 机器外壳的材质图，按形体直接画 | glyphs、palette |
| `pack_surface_rules` | 每张方块贴图用哪种材质 | surface_kinds、tech_surfaces |
| `pack_surfaces` | 写出材质图，给有屏幕的方块写 `emission` | palette、surface_rules、tech_blocks |
| `pack_items` | 物品图标总表 | palette、iso、icons_survival |
| `pack_item_rules` | 成族物品的规则表：名字对应外形、颜色、符号 | 无 |
| `pack_item_forms`、`pack_item_forms_soft` | 成族物品的外形（硬质零件、容器与软质物品） | palette |
| `pack_item_looks` | 按规则表画出图标 | item_rules、item_forms、icon_kit、glyphs、food |
| `pack_extra` | 其余方块贴图与管线贴图总表 | palette、terrain、machines、tubes |
| `pack_manifest` | 全部 JSON 清单 | palette、gui、templates、tubes |
| `gen_default_pack` | 入口：串起以上模块写出整个包 | 以上各模块 |
| `pack_modern` | 现代版的平滑画法，取默认贴图的颜色重画 | palette |
| `gen_modern_pack` | 入口：写出现代版贴图层 | modern、foliage、gen_default_pack |
| `check_pack` | 校验任意包目录 | 无（只读文件） |

`tools/test_pack.py` 的边界测试读取每个模块的引用，超出此表就失败，所以表和代码必须一起改。

## 约定

- 绘制模块只返回图像（`PIL.Image`），不写文件；写文件和命名只在 `gen_default_pack` 与 `pack_manifest`。
- 贴图名称是模块之间唯一的接口：方块条目引用贴图名，校验器核对文件存在。新增贴图要同时登记在清单里。
- 每个手写源文件不超过 300 行、24 KiB（仓库统一规则）。
