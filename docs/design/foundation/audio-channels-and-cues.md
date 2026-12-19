# 音频通道与开放声音登记设计

状态：方案已确认（对应 Issue #982）。  
约束：遵循[决策 0007](../../decisions/0007-platform-and-dlc.md)，底座不认识任何玩法包，也不内置玩法专属音效清单。

## 1. 现状复核

当前音频设置与事件模型存在以下缺口：

| 位置 | 现状 | 问题 |
| --- | --- | --- |
| `crates/mw-ui/src/settings.rs` | `Settings` 仅含 `master_volume: f32`；`FIELDS` 固定 12 项 | 无音乐、环境音、方块、移动、生物、界面等分类音量，也无失焦静音选项 |
| `crates/mw-ui/src/settings_page.rs` | “声音”页签仅渲染 `Cell::Field(Field::Volume)` | 缺少分类音量滑条与失焦静音开关布局 |
| `client/audio/src/cue.rs` | `Sound` 为固定枚举（`Step`、`Dig`、`Break`、`Place`、`Land`、`Splash`、`Hurt`、`Death`、`Eat`、`Click`） | 玩法包无法登记自有音效键、冷却与衰减参数 |
| `client/audio/src/mixer.rs` | `Category` 仅 4 类（`Movement`、`Blocks`、`Player`、`Ui`），且冷却 `COOLDOWN_MS = 80`、发声数上限 `MAX_VOICES = 16` 为硬编码常量 | 与 6 通道分类音量未对齐，且无法按音效定义覆盖冷却 |
| `client/audio/src/table.rs` | `SoundTable` 支持点分层级回退（如 `step.stone` → `step`），键无命名空间 | 未校验 `namespace:path`，也不支持显式 `fallback_id` 链与环检测 |
| `client/audio-out/src/lib.rs` | 仅实现 `Speaker::open` 打开默认设备；忽略 `Play.at` 空间位置 | 无输出设备切换、设备断开恢复与运行时回退到空后端机制 |

## 2. 六通道混音与失焦静音

### 2.1 通道划分

在 `mw-ui` 的 `settings::audio` 中定义 `SoundChannel`，统一覆盖底座与玩法包：

| 枚举变体 | 配置键 (`key`) | 界面名称 (`label`) | 典型音效 |
| --- | --- | --- | --- |
| `Music` | `music` | 音乐 | 背景配乐 |
| `Ambient` | `ambient` | 环境音 | 风雨、洞穴、环境低频 |
| `Blocks` | `blocks` | 方块 | 挖掘、破坏、放置、机关 |
| `Movement` | `movement` | 移动 | 脚步、落地、入水 |
| `Creatures` | `creatures` | 生物 | 玩家受伤/进食、生物发声 |
| `Ui` | `ui` | 界面 | 按钮点击、提示音 |

### 2.2 兼容性与有效增益公式

`AudioSettings` 作为 `Settings` 的子结构体以 `#[serde(default)]` 嵌入，默认各通道音量均为 `1.0`，`mute_unfocused` 为 `false`：

- 旧设置文件（如仅包含 `{"master_volume": 0.5}`）可无损反序列化，缺失的 `audio` 字段自动取默认值。
- 越界与 `NaN` 数值由 `clamped()` 收回 `[0.0, 1.0]`；`NaN` 收敛为 `0.0`，避免异常浮点进入混音输出。
- 实际播放增益由 `effective_gain(master, ch, focused)` 计算：
  - 当 `!focused && mute_unfocused` 时返回 `0.0`；
  - 否则返回 `clamp_unit(master) * clamp_unit(channel_volume(ch))`。

与既有 `client/audio/src/mixer.rs` 的 `Category` 过渡映射（PR 2 落地）：

- `Category::Movement` → `SoundChannel::Movement`
- `Category::Blocks` → `SoundChannel::Blocks`
- `Category::Player` → `SoundChannel::Creatures`
- `Category::Ui` → `SoundChannel::Ui`

## 3. 开放声音登记接口（`SoundRegistry`）

为允许玩法包与资源包注册任意音效而不修改底座枚举，引入字符串键 `namespace:path` 与 `SoundDef`：

- **标识校验规则**：必须且仅含一个 `:`，命名空间仅允许 `a-z`、`0-9`、`_`、`-`；路径非空，仅允许 `a-z`、`0-9`、`_`、`-`、`.`、`/`，且不得包含空分段或首尾 `/`、`.`。
- **元数据 `SoundDef`**：
  - `id`：规范化后的 `namespace:path`；
  - `channel`：所属 `SoundChannel`；
  - `cooldown_ms`：同名音效最短触发间隔（毫秒）；
  - `max_distance`：可选最大听距（`None` 表示不分方位或全局音）；
  - `fallback_id`：可选回退音效 ID，同样需符合 `namespace:path` 且不得指向自身。
- **注册表 `SoundRegistry`**：
  - 使用 `BTreeMap<String, SoundDef>` 保持确定性遍历顺序；
  - `register` 拒绝非法 ID、重复 ID、无效 `max_distance`（负数或非有限数）与自回退；
  - `resolve_chain(id)` 沿 `fallback_id` 顺序返回可用的 `SoundDef` 引用链，内置已访问集合以防止环回死循环。

### 3.1 枚举过渡策略

- 短期（PR 1–PR 2）：保留 `client/audio/src/cue.rs` 中已有 `Sound` 枚举供底座内部调用；在 `client/audio` 引入从 `Sound` 到规范化 `base:*` 键的适配映射，使内置音效与玩法包音效共用同一 `SoundRegistry` 和 `Mixer` 路径。
- 长期：新增声音优先直接通过 `SoundRegistry` 与资源包清单登记，不再向底座枚举追加玩法专属变体。

## 4. 与输出层的边界（`client/audio-out`）

- 规则与设置层（`mw-ui`、`mw-audio`）只负责通道增益计算、冷却、发声数上限与回退链解析，不接触音频设备 API。
- 输出层（`client/audio-out`）只实现播放后端：设备枚举与切换、设备拔出/失效后的重连或降级到无声 `Recorder` 后端均收敛在 `client/audio-out` 与宿主接线层，避免影响规则层可测性。

## 5. 分期 PR 拆分

1. **PR 1（本 PR）**：在 `crates/mw-ui/src/settings/audio.rs` 新增 `SoundChannel`、`AudioSettings`、`SoundDef` 与 `SoundRegistry`，以向后兼容方式嵌入 `Settings`，并补充设计文档与单元测试。
2. **PR 2（待设置页重组 #954 合入后）**：接入 `client/audio` 的 6 通道映射与 `SoundRegistry` 冷却/回退，保留 `Sound` 枚举适配层，并在 `SettingsPage` “声音”页签补齐 6 个分类音量滑条与失焦静音开关。
3. **PR 3**：在 `client/audio-out` 支持输出设备枚举、运行时切换与设备失败热回退（降级无声后端并提示用户）。
