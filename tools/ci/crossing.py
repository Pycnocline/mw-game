"""合并前只补编基本检查编不到的包：和主干新改动有交叉的，以及间接依赖 PR 改动的。

基本检查编过 PR 改到的包和直接依赖它们的包。两个各自全绿的改动合起来编不过，要么两边改了同一个包，要么一边的包（直接或间接）依赖另一边改的包。
只编这种下游的一端。隔两层以上的依赖者基本检查没编过，经转手导出仍可能坏，也要编。算不准时返回 None，由调用方照旧编整个工作区。
"""

import datetime

import basic

CODE = (".rs", ".toml", ".lock", ".json", ".wgsl", ".txt")
MANIFESTS = ("Cargo.toml", "Cargo.lock")


def owner(path, known):
    found = [(len(folder), name) for name, (folder, _) in known.items() if path.startswith(folder + "/")]
    return max(found)[1] if found else None


def closure(name, known):
    """name 直接和间接依赖的所有包。"""
    seen, todo = set(), [name]
    while todo:
        for dep in known[todo.pop()][1]:
            if dep in known and dep not in seen:
                seen.add(dep)
                todo.append(dep)
    return seen


def targets(moved, own, known, exists):
    """{工作区: 要编的包}。exists(路径) 说合并结果里还有没有这个文件。"""
    sides = [[f for f in files if f.endswith(CODE)] for files in (moved, own)]
    name = lambda f: f.rsplit("/", 1)[-1]
    if all(any(name(f) in MANIFESTS for f in files) for files in sides):
        return None
    if any(f.startswith(".cargo/") or name(f).startswith("rust-toolchain") for f in sides[0] + sides[1]):
        return None
    # 包外的数据文件可能被某处 include 进来，主干删掉或改名时查不出是谁。
    if any(owner(f, known) is None and not exists(f) for f in sides[0]):
        return None
    new, mine = ({owner(f, known) for f in files} - {None} for files in sides)
    wanted = set()
    for p in mine:
        below = closure(p, known)
        if p in new or below & new:
            wanted.add(p)
    for q in new:
        if closure(q, known) & mine:
            wanted.add(q)
    covered = mine | {n for n, (_, deps) in known.items() if deps & mine}
    wanted |= {n for n in known if n not in covered and closure(n, known) & mine}
    found = {}
    for package in sorted(wanted):
        found.setdefault(basic.workspace_of(known[package][0]), []).append(package)
    return found


def tested_from(runs):
    """基本检查最早是什么时候触发的（UTC）。那一刻的主干已经包在 CI 编过的合并结果里。"""
    stamps = [r["created_at"] for r in runs if r.get("path", "").endswith("basic.yml")]
    if not stamps:
        return None
    start = datetime.datetime.fromisoformat(min(stamps).replace("Z", "+00:00"))
    return (start - datetime.timedelta(minutes=2)).isoformat()
