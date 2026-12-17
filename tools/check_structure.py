"""离线核对源文件规模、实际清单位置和直接依赖。"""

import json
from pathlib import Path
import re
import subprocess
import sys

from project_files import ROOT, entries

MAX_LINES = 300
MAX_BYTES = 24 * 1024
SOURCE = {
    ".rs", ".js", ".mjs", ".ts", ".css", ".html", ".wgsl", ".glsl",
    ".py", ".sh", ".ps1", ".yml", ".yaml", ".toml",
}

# 目录、运行时直接依赖。只按真实包名匹配，别名不改变依赖方向。
PACKAGES = {
    "mw-core": ("crates/mw-core", set()),
    "mw-industry": ("crates/mw-industry", {"mw-core"}),
    "mw-factory": ("crates/mw-factory", {"mw-core", "serde", "serde_json"}),
    "mw-simulator": ("apps/mw-simulator", {"mw-core", "mw-industry", "serde", "serde_json"}),
    "mw-demo": ("apps/mw-demo", {"mw-factory", "serde", "serde_json"}),
    "mw-network": ("network", {
        "anyhow", "aws-lc-rs", "quinn", "rcgen", "rustls", "tempfile", "tokio",
        "tokio-rustls", "webpki-roots",
    }),
}
TEST_ONLY = {"mw-factory": {"mw-industry"}}


def source_errors(path, data):
    # 把不同检出环境的换行统一。无末尾换行的最后一行也计入。
    data = data.replace(b"\r\n", b"\n")
    lines = len(data.splitlines())
    if lines > MAX_LINES or len(data) > MAX_BYTES:
        yield (f"{path} 有 {lines} 行、{len(data)} 字节，"
               f"上限为 {MAX_LINES} 行、{MAX_BYTES} 字节，请按职责拆分")
    if path.suffix == ".rs":
        if re.search(rb"\binclude\s*!|#\s*\[\s*path\s*=", data):
            yield f"{path} 请用常规模块和显式依赖组织源码，禁止直接嵌入其他源码"
    if path.suffix == ".js" and path.parts[0] == "demo":
        if path != Path("demo/session.js") and re.search(rb"\bWebAssembly\s*\.", data):
            yield f"{path} 工厂模块只由 session.js 加载和调用"
        if path != Path("demo/renderer.js") and re.search(rb"""getContext\s*\(\s*['"]webgl""", data):
            yield f"{path} 三维上下文只由 renderer.js 创建"
        if path.name in {"renderer.js", "machines.js", "island.js"}:
            if re.search(rb"(?<![\w.])(commit|stepClock|resetWorld|restore|togglePower|togglePause|reconnect)\s*\(", data):
                yield f"{path} 绘制与地形模块不得提交生产操作"


def dependency_error(owner, dep, root):
    name = dep["name"]
    kind = dep["kind"] or "normal"
    allowed = PACKAGES[owner][1] if kind == "normal" else set()
    if kind == "dev":
        allowed = TEST_ONLY.get(owner, set())
    if name not in allowed:
        return f"{owner} 不允许依赖 {name} ({kind})"
    if name in PACKAGES:
        if not dep.get("path") or Path(dep["path"]).resolve() != root / PACKAGES[name][0]:
            return f"{owner} 必须从登记目录引用 {name}"
    elif dep.get("path") or not (dep.get("source") or "").startswith("registry+"):
        return f"{owner} 的外部依赖 {name} 不能替换为本地或远程源码目录"
    return None


def package_errors(package, workspace, root):
    name = package["name"]
    manifest = Path(package["manifest_path"]).resolve()
    if name not in PACKAGES:
        yield f"{manifest} 未登记模块 {name}"
        return
    directory = root / PACKAGES[name][0]
    expected_workspace = root / "network" if name == "mw-network" else root
    if manifest != directory / "Cargo.toml" or workspace != expected_workspace:
        yield f"{manifest} 模块 {name} 的工作区或目录错误，应位于 {directory}"
    for target in package["targets"]:
        if not Path(target["src_path"]).resolve().is_relative_to(directory):
            yield f"{manifest} 目标 {target['name']} 的入口位于模块之外"
    # 包括所有目标、可选、开发和构建依赖，不能只检查当前主机启用的功能。
    for dep in package["dependencies"]:
        error = dependency_error(name, dep, root)
        if error:
            yield f"{manifest} {error}"


def workspace_errors(root, manifests):
    found = set()
    for folder in (root, root / "network"):
        output = subprocess.check_output([
            "cargo", "metadata", "--format-version=1", "--no-deps", "--offline", "--locked",
        ], cwd=folder)
        metadata = json.loads(output)
        for package in metadata["packages"]:
            found.add(Path(package["manifest_path"]).resolve())
            yield from package_errors(package, Path(metadata["workspace_root"]).resolve(), root)
    for path in sorted(manifests - found - {root / "Cargo.toml"}):
        yield f"{path} 未加入受检工作区"


def main():
    errors = []
    manifests = set()
    count = 0
    for path in entries(ROOT):
        if path.is_symlink():
            relative = path.relative_to(ROOT)
            if relative.parts[0] in {"apps", "crates", "network", "demo", "tools"} or path.suffix.lower() in SOURCE:
                errors.append(f"{relative} 源码和模块目录不可使用符号链接")
            continue
        if path.name == "Cargo.toml":
            manifests.add(path)
        if path.suffix.lower() in SOURCE:
            count += 1
            errors.extend(source_errors(path.relative_to(ROOT), path.read_bytes()))
    errors.extend(workspace_errors(ROOT, manifests))
    if errors:
        print("\n".join(errors), file=sys.stderr)
        return 1
    print(f"已检查 {count} 个源文件和两个工作区的模块边界。")
    return 0


if __name__ == "__main__":
    sys.exit(main())
