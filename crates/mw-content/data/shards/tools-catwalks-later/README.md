# tools-catwalks-later 分片

脚手架、栈道板、绳桥、木/钢栅栏、木梯、绳梯、铁/钢/钛走道四件套（走道、护栏、梯架、楼梯）、木走道、玻璃走道、支索，共 22 个 id，均为方块。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `tier` | 档位，取自登记册说明列（栅栏 t0/t2，走道系列 t1/t3/t4，玻璃走道 t2，支索 t1，其余 t0） |
| `fields.class` | 条目类别：`temporary`、`walkway`、`fence`、`ladder`、`catwalk`、`catwalk_rail`、`catwalk_ladder`、`catwalk_stair`、`catwalk_accessory` |
| `fields.climbable`、`standable`、`place`、`dig_bare_hand`、`refund` | 脚手架：可攀爬可站立，从顶部向上连续放置，空手挖一块整根收回，只返还脚手架本身 |
| `fields.speed_bonus_permille` | 栈道板：0，不加移速；贴崖壁（`attach`） |
| `fields.walkable`、`sways` | 绳桥：可踩，可摇晃 |
| `fields.height_milli`、`jumpable`、`auto_connect`、`see_through` | 栅栏：1500（1.5 格），不能跳过，自动连接相邻栅栏与墙体；钢栅栏透视 |
| `fields.hangs_from`、`collect`、`collect_with` | 绳梯：从上方悬垂，空手或扳手点最下端整根收回 |
| `fields.auto_connect`、`wrench` | 护栏：按相邻走道自动连接，扳手可切单边 |
| `fields.joins_catwalk`、`joins` | 梯架、楼梯：与走道相连；楼梯连接上下层走道 |
| `fields.placed_from`、`runs_to`、`diagonal` | 支索：从走道端部放出，向地面斜拉 |

规则见 `mw_items::tools_catwalks_later`（`scaffold_can_place`、`scaffold_dig`、`rope_ladder_collect`、`fence_links`、`RailState`、`stair_ends`、`cable_path` 等）。

## 待设计 / 接线

- 所有条目的配方数量、耗时与机器：没有给出，本分片不含 `fields.recipes`，也没有暂定数值。
- 木梯“可连续向上放置”的具体判定、绳桥摇晃幅度、栅栏门（不在本组）：没有给出，规则只给布尔属性或不含。
- 栅栏“不能跳过”：规则按 1.5 格高度对比跳跃高度；玩家跳跃高度属角色规则，由调用方传入。
- 护栏“按相邻走道自动连接”的精确含义（朝向相邻走道一侧出护栏，还是在无走道一侧封边）没有给出，规则按“相邻有走道的边连接”实现，待确认。
- 楼梯的朝向、上下层位置关系、梯架与走道相连的方向：没有给出，规则按“背向一侧同高、朝向一侧高一格”实现，待确认。
- 支索的最大长度、承重提示的表现、斜拉的终点判定：没有给出；`cable_path` 只做整数直线步进。
- 绳梯悬垂的最大长度、栈道板“贴崖壁”的具体面向：没有给出。
- 材质（铁、钢、钛）对走道承重、耐久的差异：没有给出，仅按档位区分。
- 接线时需要：方块登记、贴图与模型、世界读写（把集合换成世界查询）、挖掘与放置事件、客户端绘制。
