# 世界管理、滚动备份与损坏恢复

**状态**　PR 1 实施中（仅底座 `crates/mw-save`，桌面端界面与命令行接线在 PR 2）。

## 1. 背景与定位（按 `3653bfa` 复核）

- `client/desktop/src/storage.rs:28` 的 `saved_worlds()` 仅按修改时间列出 `voxel-world` 与 `worlds/` 下的目录，未校验 `world.txt` 或 `.corrupt` 文件；`client/desktop/src/storage.rs:52` 的 `new_world_dir()` 仅分配新目录。
- `client/desktop/src/voxel_app/title.rs:91-111` 的 `TitleAction` 没有删除、重命名、复制、备份与恢复入口。
- `crates/mw-save/src/state.rs:106` 与 `crates/mw-save/src/store.rs:231` 在读取损坏文件时将其改名为 `.corrupt`，但缺少统一的扫描、健康分级与回退恢复接口。

依据 [决策 0007](../../decisions/0007-platform-and-dlc.md)，底座不得认识任何玩法包。世界管理、滚动备份与损坏恢复全部收敛到 `crates/mw-save`，由桌面端与联机服务端复用同一套原子操作与校验规则。

## 2. 模块与契约

底座规则源码禁止调用线程与墙钟接口，时间戳（`stamp: u64`）与保留数量（`keep_last: usize`）一律由宿主显式传入。

### 2.1 `crates/mw-save/src/backup.rs`

- 常量 `BACKUPS_DIR = "backups"`：备份统一存放于 `<world_dir>/backups/`。
- `scan_corrupt(world_dir)`：返回 `<world_dir>` 下排序后的 `.corrupt` 普通文件名列表。
- `list_backups(world_dir)`：返回 `backups/` 下匹配 `b.<stamp>` 与 `pre-restore.<stamp>` 的目录名，按 `stamp` 数值升序排列；同类以外的临时目录（如 `*.tmp`）自动忽略。目录尚不存在时返回空列表。
- `create_backup(world_dir, stamp, keep_last)`：
  1. 要求 `world_dir/world.txt` 为普通文件，且 `backups/b.<stamp>` 尚未被占用。
  2. 将 `<world_dir>` 下的普通文件（排除 `backups/` 与临时文件 `.tmp*` / `*.tmp` / `*.tmp<digits>`）流式复制并 `sync_all` 到 `backups/b.<stamp>.tmp`，完成后原子改名为 `backups/b.<stamp>`。失败时清理临时目录。
  3. 当 `keep_last > 0` 时，按数值时间戳从旧到新裁剪 `b.<stamp>`，保留最近 `keep_last` 份；`pre-restore.<stamp>` 不参与自动裁剪。
- `restore_backup(world_dir, backup_name, restore_stamp)`：
  1. 严格校验 `backup_name` 仅匹配 `b.<stamp>` 或 `pre-restore.<stamp>`，拒绝路径分隔符、遍历与符号链接；确认目标备份包含 `world.txt`。
  2. 先将当前实时文件（排除 `backups/` 与临时文件）快照到 `backups/pre-restore.<restore_stamp>`；若同名快照已存在则直接报错，不覆盖。
  3. 清理 `<world_dir>` 中的实时普通文件与 `.corrupt` 标记（保留 `backups/`）。
  4. 将所选备份内的文件逐个通过同目录临时文件 + `sync_all` + `rename` 原子写回 `<world_dir>`，返回 `pre-restore.<restore_stamp>` 名称。

### 2.2 `crates/mw-save/src/manage.rs`

- 常量 `RECORD_DISPLAY_NAME = "world.name"`：在 `WorldMeta::records` 中保存玩家可读的展示名；未设置或为空时回退到目录标识 `slug`。
- `WorldHealth`：
  - `Ok`：元数据可读且无 `.corrupt` 文件。
  - `HasCorrupt(Vec<String>)`：元数据可读，但存在被隔离的损坏文件。
  - `MetaCorrupt(String)`：缺少 `world.txt` 或无法解析。
- `WorldSummary`：包含 `slug`、`display_name`、`seed`、`spawn`、`health` 与 `backup_count`。
- 标识校验 `validate_slug`：拒绝空串、`.`、`..`、以 `.` 开头、`/`、`\` 及控制字符；所有目录操作先经 `symlink_metadata` 拒绝符号链接，避免越界访问。
- `list_worlds(root)`：根目录不存在时返回空列表；跳过非目录、非法标识与既无 `world.txt` 也无 `.corrupt` 的空目录；损坏世界必须显式返回 `HasCorrupt` 或 `MetaCorrupt`，不得静默丢弃；结果按 `slug` 升序排列。
- `rename_world(root, slug, new_slug, display_name)`：核验源目录为合法存档、目标未被占用；支持仅修改显示名；先校验 `display_name` 非空，改名后写入失败时尽力回滚目录名。
- `copy_world(root, src_slug, dst_slug, display_name)`：排除 `backups/` 与临时文件，先复制到同级隐藏临时目录 `.tmp-copy-<dst_slug>-<pid>`，可选更新 `world.name`，最后原子改名为目标目录；任一步骤失败均清理临时目录。
- `delete_world(root, slug, confirm_slug)`：强制要求 `slug == confirm_slug`，拒绝符号链接，并要求目标包含 `world.txt` 或 `.corrupt` 标记，防止误删非存档目录。

## 3. 拆分计划与后续接线

- **PR 1（本轮）**：新增 `backup.rs`、`manage.rs`、本文档及集成测试 `crates/mw-save/tests/world_management.rs`。
- **PR 2（待 `#954` 合入后）**：
  - 桌面端 `client/desktop/src/storage.rs` 与 `client/desktop/src/voxel_app/title.rs` 接入世界列表健康徽标、二次确认删除、重命名、复制、手动备份与恢复入口。
  - 定义自动滚动备份时机（如退出世界时与周期性检查点），由宿主提供 Unix 时间戳与默认 `keep_last`。
  - 联机服务端命令行提供对应的备份、列出与恢复子命令，直接复用 `mw_save::backup` 与 `mw_save::manage`。
