# tools-puzzle-vaults-later 分片

宝库后期内容的 24 个条目（数据条目 2、方块 22）。规则见 `mw_items::tools_puzzle_vaults_later`，测试见 `crates/mw-items/tests/tools_puzzle_vaults_later/`。

## 字段表

| 条目 | 字段 |
| --- | --- |
| `base:vault_room_sudoku` | `room` 第三种房间；`size` 9；`prefill` 由种子决定；`unique_solution` 真 |
| `base:vault_board_sudoku` | `right_click` 加一；`sneak_right_click` 减一；`verify` 提交后验证 |
| `base:vault_wall`、`_ceiling`、`_floor` | 档 0；`hostile_spawn` 假（敌对生物不能生成）；顶与地面 `rule` 为同墙规则 |
| `base:vault_wall_cracked`、`_ceiling_cracked`、`_floor_cracked` | 档 0；`hint` 隐藏通道（墙）；`breaks_with` 镐；`restorable` 假；顶与地面用 `same_as` 指向裂纹墙并以 `position` 标位置 |
| `base:vault_lamp_broken` | 档 0；线索与装饰；`emits_light` 假 |
| `base:vault_board_border` | 档 0；`encloses_board` 真；`reset_board_on_fail` 真 |
| `base:ui_vault_attempts` | 显示剩余尝试次数；用完后房间一段时间不响应；`penalty` 假 |
| `base:vault_room_sequence`、`_circuit` | 世界生成模板；`closes_after_first_entry` 真 |
| `base:vault_board_sequence` | 4 关，长度 `[4,6,8,10]`，`mistakes_allowed` 2 |
| `base:vault_board_circuit` | `grid` 6×6；步数越少奖励越多 |
| `base:vault_room_sweep` | 第三种模板；5×5；翻开显示邻格危险数；标出全部危险格通过；踩中只重置，无伤害 |
| `base:vault_board_sweep` | `danger_by_stage` `[4,6,8]`；布局由世界种子与坐标派生 |
| `base:vault_pedestal` | 按区域阶段选奖励袋等级 |
| `base:vault_wire_{straight,corner,tee,cross}` | 电路谜题可旋转的导线块，`shape` 为形状 |
| `base:vault_source`、`base:vault_lamp` | 电路起点；全部连通的目标 |

没有 `provisional` 条目：说明列没有“暂定”或“提议”字样（“补充”只表示来源，不算暂定）。无配方，`fields.recipes` 不存在。

## 实现取舍

- 数独：谜题由种子对基础解做数字重标与行列换位，再按种子顺序挖格，仅在仍唯一解时挖掉（`puzzle_from_seed`）；游戏板 0 为空，9 加一回到 0，0 减一到 9；提交失败板面重置回谜题。
- 序列：“允许失误 2 次”按“第 3 次失误才失败”理解；按错的一步需重按，失败后整局重置。
- 排查：危险数按八邻格；已标记的格不能翻开；踩中危险格清空翻开与标记。阶段 0、1、2 对应 4、6、8 个危险格，更高阶段取 8。
- 电路：电源按四面出线、灯任一面接电即亮；步数按导线块旋转次数计。
- 尝试次数：用完后从该刻起冷却，冷却结束次数补满；冷却内的失败不计。

## 接线暂定值（待平衡）

数独、序列记忆、排查的板面接在 `mw-mod-blocks::puzzles::site`：尝试 3 次，用完冷却 300 秒（数独提交失败与序列整局失败各扣一次，踩雷只重置不扣）；数独预填至少 40 格；序列 4 个键；棋盘种子只由板的坐标算出；通过一次给铁锭（数独 8、序列 4、排查 4），每块板只给一次。三种板不可拆（生存）。

## 待设计（说明列未给出，不编造）

- 数独预填格数（难度）、种子的来源；提交失败是否扣尝试次数。
- 尝试总次数（序列以外）与用完后的冷却时长。
- 序列记忆的按键数、演示节奏。
- 电路谜题的板面布局生成、电源出线方向、奖励随步数变化的档位与奖励内容。
- 区域阶段的数量，及阶段到奖励袋等级的对应表（`pedestal_bag_tier` 由调用方传表）。
- 裂纹顶与裂纹地面是否也禁止敌对生成；裂纹墙凿开后的通道形状。
- 各方块的配方、硬度、掉落（宝库方块是否可被玩家采集）。
