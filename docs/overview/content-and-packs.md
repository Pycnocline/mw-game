# 内容数据与资源包

## 一句话原则

**内容用数据，规则用代码，外观用资源包。** 玩法包负责登记自己的方块、物品和配方，底座提供通用接口。每个内容一个全局唯一的 `base:xxx` 标识（小写加下划线），档位用 `_t0`…`_t9` 后缀。

## 三层数据

| 层 | 位置 | 内容 | 谁读 |
| --- | --- | --- | --- |
| 设计清单（文字） | `docs/design/<类别>/content*.md` | 八个类别的“我们需要的全部内容”，含玩法循环、有意不做、待拍板 | 人 |
| 内容登记册（数据） | `crates/mw-content/data/catalog/*.json` | 清单的结构化版本，每文件至多 100 条；`mw-content::catalog` 校验“展开后每个 id 只有一个登记方” | 测试与 CI，**游戏不读** |
| 游戏内数据 | 各内容包的 `data/` 目录和 `assets/packs/default/` | 真正生效的方块、机器、配方、贴图、模型 | 游戏 |

### 登记册现状（条目数）

| 类别 | 登记条目 | 文件数 |
| --- | ---: | ---: |
| 农业与生物 bio | 612 | 8 |
| 工具与装备 tools | 435 | 5 |
| 魔法 magic | 386 | 4 |
| 世界与采掘 world | 361 | 4 |
| 电力 power | 288 | 3 |
| 终局 endgame | 245 | 3 |
| 工业核心 industry | 208 | 3 |
| 物流 logistics | 160 | 2 |
| 合计 | 2695 | 32 |

登记只说明“有这个东西、归哪个类别和来源篇、档位是几”，**不带行为**。已确认的取舍（`docs/design/confirmed-decisions.md`，40 条）规定：装饰与变体改为数据驱动展开，清单只留机制性条目；首版只做工具类首版优先项。

### 游戏内实际生效的内容

`mw_items::Catalog::default()` 不带任何内容。直接调用 `build()` 得到空物品表与空配方表。只装基础沙盒可用 `mw_sandbox::builtin()`。当前试玩的完整组合由 `mw_content::default_items()` 统一装配。

| 数据 | 数量 | 说明 |
| --- | ---: | --- |
| `blocks.json` 方块 | 295 | 资源包里声明的方块，含地形、装饰、木门、床铺、熔炉、机器、线缆、库网等 |
| `tier1.json` | 线缆 2、发电机 2、储物 1、机器 6 | 一级内容，数值和配方引用在此（底座燃料熔炉已解耦至 `mw-sandbox`） |
| `chem1.json` | 流体 13、机器 5、流体配方 5 | 早期化工 |

| 装配顺序 | 物品数 | 配方数 | 数据位置（相对 `crates/`） |
| --- | ---: | ---: | --- |
| `mw_sandbox::append_items` | 随主题文件 | 随主题文件 | `mw-sandbox/data/themes/*.json`（按主题分文件） |
| `mw_content::append_region_items` | 41 | 0 | `mw-content/data/region_items.json` |
| `mw_machine::append_items` | 66 | 77 | `mw-machine/data/{items,recipes}.json` |
| `mw_vault::append_items` | 160 | 161 | `mw-vault/data/{vault_items,vault_recipes}.json` |
| 完整试玩 | 356 | 264 | `mw_content::default_items()` |

各包向同一个 `Catalog` 追加声明。旧表中穿插的条目由 `insert_before` 指定插入位置，全部追加后再调用一次 `build()` 分配编号、解析跨表引用。库网配方需要工厂提供的材料和设备。运行 `python3 -B tools/gen_vault_data.py` 可重新生成库网两张数据表和方块表。

**差距**：设计登记 2695 条，游戏内真正有行为的内容约为其中很小一部分。扩大这个比例，主要工作是“写数据 + 接线”，而不是写规则；规则库多数已有（见 [status.md](status.md)）。

## 资源包

默认包在 `assets/packs/default/`，也可用 `MW_PACK` 指向别的包，多个包按顺序叠加（后面的覆盖前面的）。

| 文件或目录 | 作用 |
| --- | --- |
| `pack.json` | 包元数据与版本 |
| `blocks.json` | 方块声明：名称、六面贴图槽位、属性（`mw-scene::voxel::resource` 解析） |
| `textures/` | 贴图（方块、物品、界面）；缺图显示洋红黑格并记日志 |
| `models/` | 多盒子模型（线缆、管道、机器，对应 `Shape::Parts`） |
| `materials.json`、`colormaps/`、`templates/`、`compose.json` | 材质、染色、模板与叠加层合成规则（加载时合成） |
| `gui.json`、`font/` | 界面与字体 |
| `environment.json` | 环境参数；**尚未接入** |

- 贴图用**纹理数组**，图像相同的槽位共用一层，层之间不串色，也不需要图集边距。一个数组最多 2048 层，装不下的放第二页，合计 4096 层；再不够就加页（`mw-graphics` 的 `voxel::layers::PAGES`）。
- 着色器（`voxel.wgsl`、`voxel_low.wgsl`、`voxel_high.wgsl`）也来自资源包目录，缺文件或校验失败时回落到内置基础档。
- 默认包的贴图由 `tools/` 下的 `pack_*.py` 脚本生成并检查（`gen_default_pack.py`、`check_pack.py`）；预览图在项目文件的 `art/` 下。格式说明见 `docs/design/art/resource-pack-format.md`、`pack-tools.md`、`style-guide.md`。
- **尚未接入**：动画帧选择、`environment.json`、热重载。

## 加一种新机器，大致要改哪里

1. 在 `crates/mw-content/data/tier1.json`（或新建的内容文件）里写机器的数值与配方引用；
2. 在 `crates/mw-machine/src/machine_blocks.rs` 登记方块，给 `assets/packs/default/blocks.json` 补同名条目和贴图或模型。
3. 在 `crates/mw-machine/data/items.json` 和 `recipes.json` 中补物品与配方。
4. 如是新规则类（例如新的发电方式），写在对应规则包，通过 `PowerClient` 或 `MachineView` 对外，不要直接伸手读别的包内部；
5. 在 `mw-play` 里接线，并更新 `CONTRIBUTING.md` 的依赖表与 `ARCHITECTURE.md`，运行 `python3 -B tools/check_structure.py`。
