# tools-misc-later-1 分片

背包变体（工作台背包、联线背包、命名、外观、拒收过滤）、解毒戒指与饰品槽提示、延展杖（三档与四项界面数据）、伸缩臂、点火口、拉杆、14 条精英词条、四档精英奖励、睡袋、两项附近查找、五种框架形状与分层方块，共 23 条 44 个 id。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 类别：`gear`、`wear`、`combat`、`tool`（延展杖说明列未给类别，按用途记 `tool`） |
| `fields.slots` / `fields.craft_grid` / `fields.placeable_as_chest` | 工作台背包 18 格、内置 3×3 手工台、不能放置成箱子 |
| `fields.needs` / `fields.access` / `fields.out_of_coverage` | 联线背包：在联网存储覆盖范围内可开，读写一个分区，离开覆盖灰掉 |
| `fields.tint_prefix` / `fields.tint_colors` / `fields.patterns` | 背包外观沿用 `base:tint_{color8}`（8 色）加 3 种布面花纹 |
| `fields.place_limit` / `fields.connectivity` / `fields.durability_cost` | 延展杖一次放 9 / 25 / 64 块、四向相连同种方块、不耗耐久 |
| `fields.modes` / `fields.mirror_axes` / `fields.changes_limit` | 轴向锁定四种、流体模式两种、对称模式一个镜像轴且不改变数量上限 |
| `fields.capacity` / `fields.step_ms` / `fields.flame_ms` / `fields.fuel_cost` | 伸缩臂 64 块、每 250 毫秒一格；点火口 5000 毫秒火焰、不耗燃料 |
| `fields.effect` 及 `hp_mul`、`speed_pct`、`damage_pct`、`hp_per_s`、`summons`、`hp_threshold_pct` | 精英词条效果与数值：坚固 ×2、迅捷 +30%、重击 +50%、再生每秒 1、护卫 2 个、分身半血 1 个 |
| `fields.bag_tier` / `fields.bag_count` | 精英奖励：掉落同级奖励袋 1 个 |
| `fields.gate` / `fields.default_key` / `fields.radius` / `fields.highlight_ms` | 附近查找：G3/I3、Y 键、16 格、高亮 5000 毫秒 |
| `fields.shape` / `fields.drop_on_break` / `fields.layers_min` / `fields.layers_max` | 框架形状、挖下返还框架与贴面各 1 个、分层方块 1 至 8 层 |

规则见 `mw_items::tools_misc_later_1` 的 `pack`、`wand`、`wand_edit`、`bridge`、`signal`、`affix`、`gear`、`find`、`frame` 子模块。`tier` 对数据条目填 `null`（数据条目没有档位，G3/I3 这类阶段写在 `fields.gate`）。说明列没有“暂定”或“提议”的数值，因此没有条目标 `provisional`；本组没有任何配方，不写 `fields.recipes`。

## 待设计

- 全部配方（工作台背包、联线背包、延展杖三档、伸缩臂、点火口、拉杆、睡袋、框架方块的用料）：Issue 没有给出任何用量，不编造。
- 饰品栏打开的专门按键、提示行的具体颜色：未给，规则只区分“适配”与“不适配”。
- 背包命名的长度上限与字符限制、拒收过滤名单的容量：未给；规则只做去空白，名单由调用方给出。
- 联线背包绑定哪个分区、怎样切换：未给；规则只判断“覆盖内且分区等于绑定分区”。
- 延展杖：对称模式镜像面的选取方式、被挡位置的处理（当前按“可放置才选中，位置不足就少放”）、四向相连的平面取点击面所在平面、轴向锁定与对称是否同时生效：均未给，规则按上述解释实现。
- 伸缩臂：放出时被挡、最前端被他人替换时的行为（当前该步不动作）、存货装入方式：未给。
- 点火口火焰的伤害与点燃范围、重复触发的处理（当前上升沿重置为满 5 秒，不叠加）：未给。
- 拉杆的接线方向、是否可被红石类以外的信号覆盖：未给。
- 精英词条：灼烧的范围与着火时长、分身复制体的弱化比例、闪现的距离与冷却、投弹的爆炸范围、排斥的击退距离、毒性的每秒伤害与时长、汲取的回复量：说明列未给数值，不编造，分片只记行为。
- 词条的组合与互斥、精英出现概率、奖励袋内容：未给。
- 睡袋：“多数人睡觉”的阈值（当前取严格过半）、展开所需时间：未给。
- 附近查找方块的半径与默认按键：说明列只说“半径内”，规则里半径由调用方给出；联网存储授权终端的授权流程属于接线层。
- 框架：右键层数到 8 层后的行为（当前保持 8 层不回绕）、每层的厚度换算（只记层数）、贴面的选取方式与贴面能否换：未给。
