# logistics-x-later 分片

容器锁、单向管、拾取管、流体抽取管、流体筛管、流体单向阀、阀门件、程序盘、同频随身袋、拾取口、锁芯、空白盘片、伪装板、外饰框、色环、状态灯、观察段，共 17 个 id。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.targets`、`owner_and_authorised`、`devices_pass_by_identity` | 容器锁：只许所有者及授权玩家存取；管道与面件按已授权设备身份通行 |
| `fields.one_way`、`seal_and_scatter_like` | 单向管、流体单向阀：只沿箭头方向通过，封存与散落同普通管 |
| `fields.absorbs_drops`、`emits_cargo` | 拾取管：只吸入周围掉落物，不向外喷出任何货物 |
| `fields.drives`、`source` | 流体抽取管：接在储罐上，手摇、发条、电动三种动力 |
| `fields.whitelist` | 流体筛管：只放行白名单液体 |
| `fields.modes` | 阀门件：把设备一个面限定为只进、只出或封闭 |
| `fields.programs`、`copy_backup_share` | 程序盘：一盘一份程序，可复制、备份与分享 |
| `fields.code_digits`、`code_max`、`own_charge`、`changes_stock_rules` | 同频随身袋：三位频码（000 至 999），自带电量，不改变库存规则 |
| `fields.used_in`、`stores` | 拾取口、锁芯、空白盘片：各自的主件，锁芯记录所有者与授权名单 |
| `fields.look_only` | 伪装板、外饰框、色环：只改外观，不改连接、容量与传输 |
| `fields.reads_signal`、`strength_max` | 状态灯：读入 0 至 15 的信号强度，按强度变色发光 |
| `fields.transparent`、`rules_like` | 观察段：透明管，规则同同档普通管 |

规则见 `mw_logistics::logistics_x_later`（`Lock`、`FaceMode`、`Disk`、`Pouch`、`OneWay`、`absorb`、`FluidFilter`、`pick_branch`、`FluidExtractor`、`Skin`、`lamp_level`）。

## 待设计 / 接线

- 所有条目的配方数量、耗时与机器：没有给出，本分片不含 `fields.recipes`。
- 容器锁：授权名单的上限、所有者转让、撤销后在途货物的处理没有给出；规则只有所有者授权与撤销。设备身份的编号由接线方分配。
- 单向管、流体单向阀：方向以单位步长表示，与既有箭头（`Arrows`）的关系由接线方决定（可由箭头直接生成 `OneWay`）。
- 拾取管：吸取半径、每次吸取件数、频率没有给出，接线方先筛出范围内的掉落物再调用 `absorb`；满了就留在地上。
- 流体抽取管：每次抽出的毫升数没有给出，由构造参数 `ml` 给定；节拍沿用物品抽取管的 1,000 毫秒、发条最多 20 圈、电动每次 2 单位。
- 流体筛管：白名单上限没有给出；空名单规则按“不放行”处理（与物品名单约定不同，待确认）。
- 阀门件：与接驳片、管道对面件的接口由接线方调用 `FaceMode`。
- 程序盘：程序内容格式由调度台定义，规则只存字节；“分享”的权限没有给出。
- 同频随身袋：每次打开的耗电与电量上限没有给出，`open` 的费用由调用方传入；频码对应的同频箱库存不在本包，由接线方连接。
- 伪装板、色环、外饰框、观察段：只记录外观；可用的色盘、可伪装的方块范围没有给出。
- 状态灯：颜色对照表没有给出，规则只给出 1 至 15 的亮度级，0 为熄灭。
- 接线时需要：方块登记（单向管、拾取管、三种流体管、外饰框、状态灯）、物品登记（锁、盘、袋、各零件与外观件）、与既有 `Arrows`、`ItemStore`、`Tank` 的连接、存档与界面、`mw-play` 驱动。
