# mw-game 模块总览（内部开发用）

**依据**　总览以 `main` 分支 `e6b6d36` 为基准，运行时与玩法包接线口径对照[玩法装配与回放](../guides/wiring.md)。凡写“已接入桌面”，指能从桌面客户端 `mw-desktop` / `mw-play` 一路依赖并使用。写“已接入运行时”，指经 `mw-runtime` / `mw-mod-*` 接入 `mw-headless`（命令、存档与回放就绪，桌面界面按需另接）。写“未接线”，指目前没有任何包在正式依赖中引用它。

## 游戏是什么

mw-game 是第一人称体素沙盒底座，丰富的内容以模组（玩法包）运行在其上，工业工厂是其中第一个、也是最大的玩法包，先底座后工厂（[决策 0007](../decisions/0007-platform-and-dlc.md)）。桌面客户端已完成底座核心与编译期玩法包拆分：默认装配 `factory`、`vault`、`farm`、`husbandry`、`combat`、`claims`（以及 `gamepad`），也能按特性关闭玩法包运行纯底座。当前已具备标题菜单、新建（含种子）与继续世界、世界管理与备份、生存与创造、工具等级与耐久、底座燃料熔炉、木门与床铺、农耕与畜牧、敌怪与战斗、背包与合成、机器与电力、物流管线、库网、音效与界面层叠框架、联机最小闭环（`mw-net` + `mw-network`），以及一条与它共用规则的回放验证与无窗口宿主 `mw-headless`。网页控制台的本机只读年表与目录投递已接通 `mw-headless`；独立的 `mw-console*` / `mw-board` 规则库仍待接入。

## 文档目录

| 文件 | 内容 |
| --- | --- |
| 本页 | 总览、分层图、依赖方向、阅读指引 |
| [modules-world.md](modules-world.md) | 世界、生成、存档与运行时底座层的包 |
| [modules-industry.md](modules-industry.md) | 电力、机器、物流、库网、终局、魔法与产线验证包 |
| [modules-rules.md](modules-rules.md) | 生物、成长、战斗、经济、掉落与载荷等规则库，以及内容数据与界面模型 |
| [modules-client.md](modules-client.md) | 客户端各包（含 `mw-net`、`mw-hudlayout`、`mw-audio*`、`mw-vitals`），以及联机、`mw-headless` 与开发工具 |
| [dataflow.md](dataflow.md) | 启动到进世界、区块流式加载、挖放、机器与电网、存档五条数据流 |
| [content-and-packs.md](content-and-packs.md) | 内容数据与资源包怎么组织 |
| [status.md](status.md) | 完成度总表，对照设计清单 |
| [conventions.md](conventions.md) | 分支、PR、CI、命名检查、模块边界规则 |

## 整体分层

```mermaid
flowchart TB
  subgraph L7[入口与工具]
    desktop[mw-desktop 桌面入口]
    headless[mw-headless 无窗口宿主]
    sim[mw-simulator 命令行回放]
    demo[mw-demo 浏览器原型]
    mcp[mw-mcp 遥测服务]
    network[mw-network 加密连接与权威服务]
  end
  subgraph L6[客户端层 client/]
    play[mw-play 一局游戏]
    net[mw-net 联机会话门面]
    gfx[mw-graphics 渲染]
    uip[mw-uipaint 界面绘制]
    hud[mw-hudlayout 界面层叠与遮挡]
    audio[mw-audio / mw-audio-out 音效与后端]
    vitals[mw-vitals 生命氧气与伤害]
    stream[mw-stream 区块流式加载]
    player[mw-player 玩家手感]
    chat[mw-chat / mw-map]
    scene[mw-scene 场景与网格格式]
  end
  subgraph L5[内容、界面模型与玩法包胶水]
    content[mw-content 内容数据]
    sandbox[mw-sandbox 基础沙盒内容]
    items[mw-items 物品与配方接口]
    ui[mw-ui 界面模型]
    mui[mw-machine-ui]
    mods[27 个 mw-mod-* 玩法包适配]
  end
  subgraph L4[工业与规则层]
    machine[mw-machine 机器]
    logi[mw-logistics 物流]
    vault[mw-vault + vault-site 库网]
    power[mw-power 电网]
    drops[mw-drops 掉落物]
    payload[mw-payload 方块实体载荷]
    rules[生物 魔法 终局 战斗 经济 等规则库<br/>经 mw-mod-* 接入运行时]
  end
  subgraph L3[运行时、存档与生成]
    runtime[mw-runtime 运行时底座]
    save[mw-save]
    migrate[mw-migrate]
    worldgen[mw-worldgen]
    fluid[mw-fluidfield]
  end
  subgraph L2[世界核心]
    world[mw-world 体素世界]
  end
  desktop --> play & net & gfx & uip & hud & audio & chat & mui & runtime
  net --> network & world
  network --> runtime & save & world
  headless --> runtime & mods & worldgen & content
  play --> stream & player & vitals & runtime & sandbox & worldgen
  play -. 可选特性 .-> machine & logi & vault & power & content
  mods --> runtime & rules
  gfx --> scene
  stream --> scene & world
  scene --> player & world
  scene -. workshop 特性 .-> machine
  content --> sandbox & machine & vault & items & power
  sandbox --> items & world
  items --> payload
  machine --> power & logi & save & world & items & sandbox & payload
  vault --> items & world & worldgen
  logi --> power & world & payload
  runtime --> save & migrate
  migrate --> save
  save --> world
  worldgen --> world & fluid
  sim --> core[mw-core / mw-industry]
  demo --> machine
```

箭头指向被依赖方，虚线表示可选 Cargo 特性。`mw-world`、`mw-power`、`mw-genome`、`mw-drops`、`mw-payload`、`mw-hudlayout`、`mw-audio`、`mw-vitals` 都不依赖其他项目包。`mw-items` 默认不含物品或配方，沙盒和扩展包各自提供数据。图形、窗口、声卡只出现在客户端层（`mw-graphics`、`mw-uipaint`、`mw-audio-out`、`mw-desktop`）。

## 三条核心设计原则

1. **模拟与渲染分开。** 规则全是整数运算，时间用毫秒整数，不读系统时钟，不用随机数发生器以外的非确定来源。同一份输入在任何机器上得到同一结果，才能做回放对照、离线结算和联机同步。
2. **世界只有一个写入者。** 玩家、机器、流体、生物都只“提出改动”，由运行时或游戏会话统一写入世界并发出变更事件。
3. **规则库不认识彼此的内部。** 跨包只走公开类型和 trait（例如机器通过 `MachineView`/`ItemIo` 与外界交互，电网通过 `PowerClient`，方块实体搬运通过 `BlockEntityPayload`，存档通过 `Persist`）。依赖方向由 `tools/check_structure.py` 在 CI 里强制，详见 [conventions.md](conventions.md)。

## 规模速览

以下规模数字按 `e6b6d36` 实测统计，物品与配方拆分见[各包数据表](content-and-packs.md)。

- 项目内共有 **104 个 Cargo 包**：`crates/` 下 85 个（58 个底座/规则/运行时包 + 27 个 `mw-mod-*` 玩法包适配），`client/` 下 14 个，`apps/` 下 4 个（`mw-simulator`、`mw-demo`、`mw-mcp`、`mw-headless`），`network/` 下 1 个（`mw-network`），另有浏览器原型 `demo/`、网页控制台前端 `web/`。
- `crates/` 下目前仅剩 **5 个**零反向依赖包（等待控制台/团队板宿主接入）：`mw-board`、`mw-console`、`mw-console-alerts`、`mw-console-auth`、`mw-console-series`。
- 内容登记册共 2695 条设计条目（32 个 JSON 分片）；游戏内默认资源包与完整目录含 **295** 个方块、**356** 个物品、**264** 条配方。

## 怎么用这套文档讨论

- 想知道“某件事该改哪个包”：先看本页分层图，再到对应 modules 文件查那个包的“做什么、不做什么”。
- 想知道“能不能交给别人独立做”：看各包的“依赖与被依赖”和“负责方”，零依赖的规则库最适合独立开发。
- 想知道“还差什么”：直接看 [status.md](status.md)。
