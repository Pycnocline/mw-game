# magic-essence-research-1 分片

四种基谐、六种合谐、研究样本与谐质瓶、注谐底座、谐锅、谐场塔、研究台、合成器、工作台、读数牌、谐谱读取仪、研究笔记，以及八个研究项数据标识，共 30 项。

## 字段表

| 字段 | 适用条目 | 含义 |
| --- | --- | --- |
| `fields.essence` | 谐质 | 对应 `mw_magic::Essence::key`（炽为 `heat`，烬为 `ash`） |
| `fields.base` / `fields.splittable` | 谐质 | 是否基谐；合谐 `splittable` 恒为 `false`（不可拆回基谐） |
| `fields.recipes` | 合谐 | 合成器配方：`inputs`、`outputs`、`ms`、`energy`、`machine` |
| `fields.capacity` / `kinds_per_vial` | 谐质瓶 | 一瓶 16 谐、只装一种 |
| `fields.role` / `tier_range` / `max_per_table` / `symmetry` | 注谐底座 | 中心或副底座，档位 0 至 3，副底座最多 8 个、按对称成对 |
| `fields.extract_fraction` / `kinds` / `per_kind_cap` | 谐锅 | 析出一半；4 种各 20 谐 |
| `fields.shows` | 读数牌、谐谱读取仪 | 显示的内容 |
| `fields.unlocks_names` | 研究项 | 解锁对象的中文名（对象 id 由各自分片登记，此处不编造） |

规则见 `mw_magic::magic_essence_research_1`。合谐配方的 1 秒、5 能为提议值，合谐条目整条标 `provisional`（配比“各 1 谐得 2 谐”本身不是提议）；谐质瓶、合成器、工作台同样为提议。

## 待设计

- 谐场塔每秒取用量：说明列只写“固定量”，没有数值，没有编造（规则复用已有 `Tower`）。
- 研究台各研究项所需样本谐谱：未给，规则只提供 `Research::unlock(id, need)`，由调用方传入。
- 谐锅“4 种各 20 谐”按容量上限理解（最多 4 种、每种 20）；若原意是别的含义需评审确认。
- 注谐底座的“下方供料口”接口与稳定度之外的数值：未给。
- 谐工作台额外耗谐的具体配方、手持谐导棒的容量：未给。
- 合成器仓容：未给，规则里为构造参数。
- 研究项解锁的对象 id（析谐炉、注谐台等）：不在本分组，未编号。
