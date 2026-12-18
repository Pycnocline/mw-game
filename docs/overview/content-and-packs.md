# 内容数据与资源包

## 一句话原则

**内容用数据，规则用代码，外观用资源包。** 新增一种方块、物品、配方，应尽量只改数据文件；规则包里不写具体内容。每个内容一个全局唯一的 `base:xxx` 标识（小写加下划线），档位用 `_t0`…`_t9` 后缀。

## 三层数据

| 层 | 位置 | 内容 | 谁读 |
| --- | --- | --- | --- |
| 设计清单（文字） | `docs/design/<类别>/content*.md` | 八个类别的“我们需要的全部内容”，含玩法循环、有意不做、待拍板 | 人 |
| 内容登记册（数据） | `crates/mw-content/data/catalog/*.json` | 清单的结构化版本，每文件至多 100 条；`mw-content::catalog` 校验“展开后每个 id 只有一个登记方” | 测试与 CI，**游戏不读** |
| 游戏内数据 | `crates/mw-content/data/{tier1,chem1}.json`、`crates/mw-items/data/*.json`、`assets/packs/default/` | 真正生效的方块、机器、配方、贴图、模型 | 游戏 |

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

| 数据 | 数量 | 说明 |
| --- | ---: | --- |
| `blocks.json` 方块 | 276 | 资源包里声明的方块，含地形、装饰、机器、线缆、库网等 |
| `tier1.json` | 线缆 2、发电机 2、储物 1、机器 5 | 一级内容，数值和配方引用在此 |
| `chem1.json` | 流体 13、机器 5、流体配方 5 | 早期化工 |
| `mw-items` 物品 / 配方 | 69 / 55 | 手工合成与普通机器 |
| 库网物品 / 配方 | 160 / 161 | 由 `tools/gen_vault_data.py` 生成 |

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

- 贴图用**纹理数组**，每个槽位一层，层之间不串色，也不需要图集边距。
- 着色器（`voxel.wgsl`、`voxel_high.wgsl`）也来自资源包目录，缺文件或校验失败时回落到内置基础档。
- 默认包的贴图由 `tools/` 下的 `pack_*.py` 脚本生成并检查（`gen_default_pack.py`、`check_pack.py`）；预览图在项目文件的 `art/` 下。格式说明见 `docs/design/art/resource-pack-format.md`、`pack-tools.md`、`style-guide.md`。
- **尚未接入**：动画帧选择、`environment.json`、热重载。

## 加一种新机器，大致要改哪里

1. 在 `crates/mw-content/data/tier1.json`（或新建的内容文件）里写机器的数值与配方引用；
2. 在 `assets/packs/default/blocks.json` 里声明对应方块，补贴图或模型；
3. 如需新的配方，写进 `crates/mw-items/data/recipes.json` 或机器配方表；
4. 如是新规则类（例如新的发电方式），写在对应规则包，通过 `PowerClient` 或 `MachineView` 对外，不要直接伸手读别的包内部；
5. 在 `mw-play` 里接线，并更新 `CONTRIBUTING.md` 的依赖表与 `ARCHITECTURE.md`，运行 `python3 -B tools/check_structure.py`。
