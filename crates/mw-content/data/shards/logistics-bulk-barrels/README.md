# logistics-bulk-barrels 分片

散货桶、扩容环、溢出销毁件、搬运钩、桶板、名牌共 6 项。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.capacity`、`kinds`、`kind_lock_closable` | 散货桶：单品种 4,096 件，品种锁可关 |
| `fields.capacity_add`、`max_per_barrel` | 扩容环：每个加 4,096 件，一桶最多 4 个 |
| `fields.destroys_when_full`、`confirm_kind_once`、`applies_to` | 溢出销毁件：满后销毁，须对品种确认一次；桶、抽屉柜、单品库、单液库通用 |
| `fields.seals_with_contents`、`seals`、`can_sprint_while_held`、`max_carried` | 搬运钩：钢柜或散货桶连同内容封存，持有时不能疾跑、只能拿一个 |
| `fields.made_from` | 桶板：木板与铁件合成（只有材料名，没有数量） |
| `fields.shows_custom_name`、`attaches_to`、`face` | 名牌：贴在桶、抽屉、库的正面，显示自定义名称 |

规则见 `mw_logistics::logistics_bulk_barrels`。品种锁的解释为：锁在（默认）时，清空后桶仍记住品种；锁关（`set_lock_open(true)`）时，清空后桶忘记品种并可装别的品种。这是实现方的解读，待设计确认。

## 待设计

- 桶板、名牌、扩容环、溢出销毁件、散货桶的配方数量、耗时与机器：没有给出，本分片不含 `fields.recipes`。
- 名称长度上限：没有给出。
- 搬运钩封存钢柜的规则：钢柜不在本包，只登记“可封存”，规则只实现散货桶。
- 溢出销毁件在抽屉柜、单品库、单液库上的接入：`OverflowVoid` 以通用品种编号提供，接线由后续任务做。
- 品种锁的操作入口与界面提示：没有给出。
