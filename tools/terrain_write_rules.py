"""防止 `client/play/src/` 新增绕过地形域的直接 `set_block` / `set_block_with` 调用。

#1398 已把 `packs/farm.rs`、`packs/farm_ops.rs`、`bucket_use.rs`、`container_edits.rs`
改走 `mw_mod_terrain::commit`（因此不得出现在下方豁免表中）。
其余豁免项只覆盖有意保留的入口或尚未单开 PR 迁移的历史调用，并按精确上限锁定。
"""

from rust_rules import _groups, _production

PLAY_SRC = ("client", "play", "src")

# 允许的 `set_block` / `set_block_with` 非测试调用上限，按仓库相对路径登记。
ALLOWED_DIRECT_WRITES = {
    # 地形域写适配器本体，仅由 `mw_mod_terrain::commit` 调用。
    "client/play/src/actions/writer.rs": 1,
    # `VoxelGame::set_block` 公共封装方法本体。
    "client/play/src/game.rs": 1,
    # 有意保留的无玩家宿主/缺少命中面直接写路径（见 #1398）。
    "client/play/src/game_edit.rs": 1,
    # 远程联机局 `Host::Remote` 客户端纯显示预测与回滚，无本地地形域状态（见 #1398）。
    "client/play/src/remote/edits.rs": 3,
    # 其余历史直接写入口：暂不在 #1398 范围内，锁定数量避免新增旁路。
    "client/play/src/area_tool.rs": 1,
    "client/play/src/beds.rs": 2,
    "client/play/src/bucket_use/campfire.rs": 1,
    "client/play/src/circuit.rs": 2,
    "client/play/src/crew_api.rs": 1,
    "client/play/src/doors.rs": 6,
    "client/play/src/expedition.rs": 1,
    "client/play/src/megabuild.rs": 1,
    "client/play/src/openable/ruins.rs": 1,
    "client/play/src/packs/combat_sites.rs": 1,
    "client/play/src/physics_host/blast/torch.rs": 1,
    "client/play/src/precipitation.rs": 1,
    "client/play/src/press_line_use.rs": 1,
    "client/play/src/production_hooks.rs": 1,
    "client/play/src/quick_machine/upgrade.rs": 1,
    "client/play/src/set_block.rs": 1,
    "client/play/src/spaces/fleet/debris.rs": 2,
    "client/play/src/spaces/fleet/preset.rs": 1,
    "client/play/src/spaces/rotors/build.rs": 1,
    "client/play/src/utility.rs": 1,
    "client/play/src/vault_tools.rs": 3,
    "client/play/src/voyage/travel.rs": 1,
}


def _is_test_path(path):
    parts = path.parts[len(PLAY_SRC):]
    return (
        path.name == "tests.rs"
        or path.name.endswith("_tests.rs")
        or "tests" in parts
    )


def _count_direct_calls(tokens):
    total = 0
    for i, token in enumerate(tokens):
        if isinstance(token, tuple):
            total += _count_direct_calls(list(_production(token[1:])))
        elif (
            token in ("set_block", "set_block_with")
            and i > 0
            and tokens[i - 1] == "."
        ):
            total += 1
    return total


def source_errors(path, data):
    """检查单个 `client/play/src/` Rust 源文件是否新增非测试直接写格子调用。"""
    if path.suffix != ".rs" or path.parts[:len(PLAY_SRC)] != PLAY_SRC:
        return
    if _is_test_path(path):
        return
    count = _count_direct_calls(list(_production(_groups(data.decode("utf-8")))))
    key = path.as_posix()
    limit = ALLOWED_DIRECT_WRITES.get(key, 0)
    if count > limit:
        yield (
            f"{key} 有 {count} 处非测试 set_block/set_block_with 调用，"
            f"上限为 {limit}；请改走地形域提交通道（见 #1398）"
        )
