# magic-essence-research-2 分片

七个研究项与纺织选矿研究项的数据标识、谐场勘测仪、谐粉、共振晶，共 11 项。

## 字段表

| 字段 | 适用条目 | 含义 |
| --- | --- | --- |
| `fields.unlocks_names` | 研究项 | 解锁对象的中文名（对象 id 由各自分片登记，此处不编造）；`unlocks_open_ended` 表示说明列写“等”，清单不完整 |
| `fields.zones` / `shows` / `energy` / `hand_held` | 谐场勘测仪 | 所在区加相邻 8 区共 9 区，显示当前值、上限与恢复，不耗能（提议） |
| `fields.stability` / `fields.manifest` | 共振晶 | 稳定度 50，清单为韧 10、铸 10（均为提议，键为 `Essence::key`） |
| `fields.used_for` / `product_of` | 共振晶 | 棒头、护符与高阶注谐的辅料；注谐产物 |
| `fields.source` / `used_by` | 谐粉 | 来源（谐锅与析谐副产）与用途（熬釜、注谐辅料） |

规则见 `mw_magic::magic_essence_research_2`：`survey` 读 9 个区、`start_crystal` 按稳定度 50 核对布局后才创建注谐进度、`Unlocks` 记录团队已解锁的研究项。勘测仪与共振晶标 `provisional`。

## 待设计

- 各研究项所需样本谐谱与解锁确认流程：未给，没有编造。
- 谐粉的产出量、析谐副产比例与在熬釜、注谐中的用量：未给。
- 共振晶“稳定度 50”按注谐要求的稳定度理解（基准 40 加 1 对副底座对称恰为 50）；若原意不同需评审确认。
- 共振晶在棒头、护符中的具体用量：未给。
- 勘测仪在世界边缘无谐场的区如何显示：未给，规则用 `None`。
- 各研究项解锁对象的 id：不在本分组，未编号。
