# 底座本地化设计（Issue #980）

## 状态与范围

本篇记录底座本地化层的复核结论、格式约定与分期落地计划，对应 [决策 0007](../../decisions/0007-platform-and-dlc.md)“底座不认识任何玩法包”的边界要求。

- 第一期（PR 1，当前）：在 `crates/mw-core/src/i18n.rs` 提供纯 `std` 的语言标识、语言表解析、多层叠加、回退查询、缺键记录、单遍占位符插值与 `TextMsg` 消息载体。
- 第二期（PR 2）：在 `assets/packs/default/lang/` 落盘 `zh_cn.txt` 与 `en_us.txt`，接线客户端语言切换与资源包叠加，迁移 `crates/mw-ui`、`client/chat`（及后续 `client/desktop`）硬编码文本。
- 第三期（PR 3）：增加静态检查脚本，阻止已迁移目录新增写死中文显示字符串，并接入 CI。

## 复核现状（基于 `3653bfa`）

- 源码中的中文字符串字面量（已排除注释）：
  - `client/desktop/src`：共 210 处（非测试文件 169 处，测试文件 41 处）；
  - `crates/mw-ui/src`：共 167 处（均为非测试文件）；
  - `client/chat/src`：共 45 处（均为非测试文件）；
  - `client/play/src` 约 139 处。
- 在 `client/`、`crates/`、`assets/`（排除 `Cargo.lock`）中搜索 `locale`、`i18n`、`lang` 均为 0 处命中。
- `assets/packs/default/` 的 `blocks.json`、`pack.json`、`gui.json` 不含中文显示名；`sounds.txt` 已使用 UTF-8、`#` 注释、`key = value` 的纯文本资源包风格。

## 格式与架构约定

### 1. 语言标识 `Locale`

- 默认语言常量：`DEFAULT_LOCALE = "zh_cn"`。
- 合法形式：去除首尾空白并转小写后，仅允许 ASCII `[a-z0-9_]+`，非空，长度不超过 32。

### 2. 资源包语言文件：`lang/<locale>.txt`

沿用 `assets/packs/default/sounds.txt` 的纯文本风格，零外部依赖即可解析：

```text
# 注释行以 # 开头（允许前导空白）
ui.menu.resume = 继续游戏
ui.menu.quit = 退出
msg.pickup = 获得 {count} 个 {item}
msg.line = 第一行\n第二行
```

解析规则：

- UTF-8 编码；忽略空行与 `#` 开头的注释行。
- 按首个 `=` 切分键值；键名去除首尾空白，值去除首尾空白后再反转义。
- 键名仅允许非空 ASCII `[a-z0-9_.:-]+`。
- 转义序列支持 `\n`、`\r`、`\t`、`\\`，未知转义或孤立末尾反斜杠报错。
- 单个文件内禁止重复键。
- 如需保留值首尾空白，使用转义表达或后续版本约定专门语法。

### 3. 多层叠加与回退链

- 每个资源包或玩法包可在各自目录提供 `lang/<locale>.txt`，按加载顺序调用 `Localizer::load_layer` 叠加；后加载层覆盖同键词条。
- 底座只提供通用注册与查找接口，不写死任何玩法包键名或词条。
- 查询回退顺序：
  1. 当前激活语言 `active`；
  2. 回退语言 `fallback`（默认 `zh_cn`）；
  3. 键名本身。
- `tr(&mut self, key)` 在回退至键名本身时把键记入 `missing_keys` 集合，便于开发期统计与排查；`tr_peek(&self, key)` 执行只读查询。

### 4. 占位符插值与联机消息 `TextMsg`

- 支持命名占位符 `{name}` 与位置占位符 `{0}`、`{1}`…
- 采用单遍扫描替换：先按非空名称匹配，再按十进制下标匹配位置参数；未知占位符（含空 `{}`）原样保留。
- 被替换进去的参数值不再二次扫描，因此参数里包含 `{other}` 不会被二次展开。
- 联机或模拟层下发给玩家的可读提示统一使用 `TextMsg { key, args }`，由各客户端按自身激活语言调用 `Localizer::format_msg` 渲染。

### 5. 键命名建议

| 类别 | 前缀示例 | 说明 |
| --- | --- | --- |
| 通用界面 | `ui.*` | 菜单、按钮、HUD 标题 |
| 按键与设置 | `key.*`、`settings.*` | 键位名、设置项标题与说明 |
| 聊天与命令 | `chat.*` | 命令帮助、参数错误与执行反馈 |
| 方块与物品 | `block.<ns>:<id>`、`item.<ns>:<id>` | 资源包显示名 |
| 通用消息 | `msg.*` | 服务端与事件系统下发的 `TextMsg` |
| 玩法包私有文本 | `<ns>.*` | 由对应玩法包自带语言文件提供 |

## 字体回退现状与建议

`client/desktop/src/storage.rs`（第 153 至 206 行）当前的字体加载顺序：

1. 环境变量 `MW_FONT`；
2. 沿 `current_dir` 与 `current_exe` 祖先目录查找包内字体 `assets/fonts/cjk.ttf`；
3. 系统字体回退：Windows `WINDIR/Fonts` 与 macOS `/System/Library/Fonts`（当前尚未配置 Linux 系统字体回退路径）；
4. 将找到的字体以 `"cjk"` 追加至 `egui::FontDefinitions` 各字体族末尾。

后续接入多语言时，建议保持 `MW_FONT` → 包内字体（按语言补充回退）→ 三平台系统字体的顺序，并允许资源包携带附加字体文件。

## 风险与后续确认

- PR 2 迁移 `crates/mw-ui` 与 `client/chat` 时，需同步确认默认资源包 `lang/zh_cn.txt` 与 `lang/en_us.txt` 的生成或维护责任。
- PR 3 静态检查脚本需区分测试文件与业务源码，避免误报测试断言里的样例中文。
