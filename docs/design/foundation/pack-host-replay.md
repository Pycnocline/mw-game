# 双宿主迁移第一步的固定输入与清单

跟进 #1143 和 #1144，执行[分步迁移方案](simulation-hosts.md)的第一步。当前比对范围是装配、存档世代和清单恢复。箱子、熔炉、玩家物品交接等玩法仍按各自的迁移步骤验收。

## 开档与重开

- 单机开档先取得世界锁，读取同一代世界记录，再决定注册表。开服入口使用 `AuthorityConfig::from_saved`，显式指定包集合的嵌入方沿用 `AuthorityConfig::new`。两边都用 `resolve_packs`，需要启用的包按 `PackPlan.ordered` 排序。
- `packs.active` 保存当前必需内容，空串明确表示纯底座。`packs` 保存含休眠包的历史版本。两项使用同一种稳定文本编码，随世界存档批次提交。恢复旧档时，只有缺少当前记录才回退到历史记录。开服另核对运行时已存的版本，两个来源取各包的较高版本，防止降级。
- 没有任何包记录时，单机保留旧版默认设置，实时服务端沿用原有基础组合。缺少本代启用的内容时默认拒绝自动开档。管理员可用 `--missing-packs keep-dormant` 显式保留未安装包的记录。使用 `--missing-packs refuse` 恢复严格检查。纯外观资源不进入必需清单。
- 工厂开关对应五个接线模块，库网还依赖工厂。为读取旧的数字物品编号，内置物品表沿用原注册顺序。有清单的玩法回调按依赖顺序运行，未声明清单的扩展保留输入顺序。卸载后立即更新世界配置、当前清单和联机要求，现有物品句柄保持不变。

## 可复核的输入

[双宿主测试](../../../client/net/tests/pack_hosts.rs)以种子 7 建档，玩家 7 读取区块 `(0,0,0)`。开服前逆序提供已安装清单，通过真实连接以操作号 100 取场景。服务端推进一刻并存档，再次开服并切回单机。断言的顺序独立列出，重开时不得从休眠记录补回已停包。

| 建档选择 | 每次恢复的顺序 |
|---|---|
| 纯底座 | 空 |
| 农耕与畜牧 | farm、husbandry |
| 战斗、工厂与库网 | combat、fluidfield、logistics、machine、power、structure、vault |

[挂载测试](../../../client/play/tests/pack_mount.rs)记录实际注册和运行回调，先传依赖方再传被依赖方，要求被依赖方先执行。重复标识必须在注册前拒绝。[清单测试](../../../client/play/tests/host_catalog.rs)遍历已编译开关组合，并对照两种宿主的域名、版本和依赖。[旧档测试](../../../client/play/tests/pack_selection.rs)保留缺键、显式空选择、未知内容、停用与重启场景。[服务端测试](../../../network/tests/authority_packs.rs)覆盖两个版本来源、损坏记录及缺包策略。

在项目根目录运行以下检查。客户端在自己的工作区目录选择工具链。

```sh
(cd client && cargo test --locked -p mw-net --test pack_hosts)
(cd client && cargo test --locked -p mw-play --test pack_mount --test pack_selection --test host_catalog)
(cd client && cargo test --locked -p mw-play --no-default-features --test pack_mount --test pack_selection --test host_catalog)
(cd network && cargo test --locked --test authority_packs)
```
