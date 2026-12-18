"""离线核对源文件规模、实际清单位置、直接依赖和锁定的客户端依赖。"""

import json
from pathlib import Path
import re
import subprocess
import sys
import tomllib

import foundation_rules as foundation
from project_files import ROOT, WORKSPACES, entries

MAX_LINES = 300
MAX_BYTES = 24 * 1024
SOURCE = {
    ".rs", ".js", ".mjs", ".ts", ".css", ".html", ".wgsl", ".glsl",
    ".py", ".sh", ".ps1", ".yml", ".yaml", ".toml",
}

# 目录、运行时直接依赖。只按真实包名匹配，别名不改变依赖方向。
PACKAGES = {
    "mw-core": ("crates/mw-core", set()),
    "mw-settle": ("crates/mw-settle", {"serde", "serde_json"}),
    "mw-genome": ("crates/mw-genome", {"serde", "serde_json"}),
    "mw-power": ("crates/mw-power", set()),
    "mw-bridge": ("crates/mw-bridge", {"serde", "serde_json"}),
    "mw-power-opt": ("crates/mw-power-opt", {"mw-power"}),
    "mw-magic": ("crates/mw-magic", {"mw-power"}),
    "mw-reactor": ("crates/mw-reactor", set()),
    "mw-structure": ("crates/mw-structure", {"mw-world", "serde", "serde_json"}),
    "mw-oredist": ("crates/mw-oredist", {"mw-worldgen", "mw-fluidfield", "serde", "serde_json"}),
    "mw-machine": ("crates/mw-machine", {"mw-power", "mw-world", "mw-logistics", "mw-save", "mw-payload"}),
    "mw-thermal": ("crates/mw-thermal", set()),
    "mw-industry": ("crates/mw-industry", {"mw-core"}),
    "mw-crops": ("crates/mw-crops", {"mw-genome", "serde", "serde_json"}),
    "mw-steward": ("crates/mw-steward", {"serde", "serde_json"}),
    "mw-logistics": ("crates/mw-logistics", {"mw-world", "mw-power", "mw-payload"}),
    "mw-pathfind": ("crates/mw-pathfind", set()),
    "mw-vault": ("crates/mw-vault", set()),
    "mw-culture": ("crates/mw-culture", {"mw-genome", "serde", "serde_json"}),
    "mw-console": ("crates/mw-console", {"serde", "serde_json"}),
    "mw-endgame": ("crates/mw-endgame", set()),
    "mw-gates": ("crates/mw-gates", set()),
    "mw-endgame-grid": ("crates/mw-endgame-grid", {"mw-endgame", "mw-power"}),
    "mw-vault-site": ("crates/mw-vault-site", {"mw-vault", "mw-world"}),
    "mw-survey": ("crates/mw-survey", {"mw-world", "mw-save"}),
    "mw-factory": ("crates/mw-factory", {"mw-core", "serde", "serde_json"}),
    "mw-husbandry": ("crates/mw-husbandry", {"mw-genome", "serde", "serde_json"}),
    "mw-console-series": ("crates/mw-console-series", set()),
    "mw-items": ("crates/mw-items", {"mw-payload", "serde", "serde_json"}),
    "mw-payload": ("crates/mw-payload", set()),
    "mw-drops": ("crates/mw-drops", set()),
    "mw-board": ("crates/mw-board", {"serde", "serde_json"}),
    "mw-diet": ("crates/mw-diet", {"serde", "serde_json"}),
    "mw-gear": ("crates/mw-gear", {"serde", "serde_json"}),
    "mw-research": ("crates/mw-research", set()),
    "mw-ui": ("crates/mw-ui", {"mw-items", "serde", "serde_json"}),
    "mw-rites": ("crates/mw-rites", {"serde", "serde_json"}),
    "mw-world": ("crates/mw-world", set()),
    "mw-chronicle": ("crates/mw-chronicle", {"serde"}),
    "mw-wire": ("crates/mw-wire", {"mw-world"}),
    "mw-worldgen": ("crates/mw-worldgen", {"mw-world", "mw-fluidfield"}),
    "mw-ruins": ("crates/mw-ruins", {"mw-world", "mw-worldgen"}),
    "mw-save": ("crates/mw-save", {"mw-world"}),
    "mw-console-auth": ("crates/mw-console-auth", {"serde", "serde_json", "sha2"}),
    "mw-migrate": ("crates/mw-migrate", {"mw-save"}),
    "mw-fluidfield": ("crates/mw-fluidfield", {"mw-save"}),
    "mw-gridstore": ("crates/mw-gridstore", set()),
    "mw-content": ("crates/mw-content", {"mw-machine", "mw-items", "mw-world", "mw-power", "serde", "serde_json"}),
    "mw-claims": ("crates/mw-claims", {"mw-world", "serde", "serde_json"}),
    "mw-machine-ui": ("crates/mw-machine-ui", {"mw-machine", "mw-logistics", "mw-items", "mw-ui"}),
    "mw-combat": ("crates/mw-combat", {"serde", "serde_json"}),
    "mw-telemetry": ("crates/mw-telemetry", {"serde_json"}),
    "mw-console-alerts": ("crates/mw-console-alerts", {"serde", "serde_json"}),
    "mw-bench": ("crates/mw-bench", {"mw-core", "serde_json"}),
    "mw-mcp": ("apps/mw-mcp", {"mw-telemetry", "serde_json"}),
    "mw-wear": ("crates/mw-wear", {"serde", "serde_json"}),
    "mw-simulator": ("apps/mw-simulator", {"mw-core", "mw-industry", "serde", "serde_json"}),
    "mw-session": ("crates/mw-session", set()),
    "mw-demo": ("apps/mw-demo", {"mw-factory", "serde", "serde_json"}),
    "mw-economy": ("crates/mw-economy", {"serde", "serde_json"}),
    "mw-runtime": ("crates/mw-runtime", {"mw-save", "mw-migrate", "mw-telemetry", "rayon"}),
    "mw-mod-power": ("crates/mw-mod-power", {"mw-runtime", "mw-power", "mw-power-opt"}),
    "mw-mod-structure": ("crates/mw-mod-structure", {"mw-runtime", "mw-structure", "mw-world", "mw-content"}),
    "mw-mod-machine": ("crates/mw-mod-machine", {"mw-runtime", "mw-machine", "mw-power", "mw-power-opt", "mw-structure", "mw-world"}),
    "mw-mod-settle": ("crates/mw-mod-settle", {"mw-runtime", "mw-settle"}),
    "mw-mod-logistics": ("crates/mw-mod-logistics", {"mw-runtime", "mw-logistics", "mw-power", "mw-world"}),
    "mw-mod-fluidfield": ("crates/mw-mod-fluidfield", {"mw-runtime", "mw-fluidfield"}),
    "mw-mod-drops": ("crates/mw-mod-drops", {"mw-runtime", "mw-drops"}),
    "mw-mod-vault": ("crates/mw-mod-vault", {"mw-runtime", "mw-vault", "mw-vault-site", "mw-world"}),
    "mw-mod-thermal": ("crates/mw-mod-thermal", {"mw-runtime", "mw-thermal"}),
    "mw-mod-gridstore": ("crates/mw-mod-gridstore", {"mw-runtime", "mw-gridstore"}),
    "mw-mod-research": ("crates/mw-mod-research", {"mw-runtime", "mw-research"}),
    "mw-mod-diet": ("crates/mw-mod-diet", {"mw-runtime", "mw-diet"}),
    "mw-mod-gear": ("crates/mw-mod-gear", {"mw-runtime", "mw-gear", "mw-wear"}),
    "mw-mod-economy": ("crates/mw-mod-economy", {"mw-runtime", "mw-economy"}),
    "mw-headless": ("apps/mw-headless", {"mw-runtime", "mw-mod-power", "mw-save", "mw-world"}),
    "mw-network": ("network", {
        "anyhow", "aws-lc-rs", "quinn", "rcgen", "rustls", "tempfile", "tokio",
        "tokio-rustls", "webpki-roots",
    }),
    "mw-scene": ("client", {"mw-factory", "mw-player", "mw-world", "glam", "serde", "serde_json"}),
    "mw-player": ("client/player", {"glam", "mw-world"}),
    "mw-chat": ("client/chat", set()),
    "mw-map": ("client/map", set()),
    "mw-vitals": ("client/vitals", set()),
    "mw-audio": ("client/audio", set()),
    "mw-audio-out": ("client/audio-out", {"mw-audio", "rodio"}),
    "mw-stream": ("client/stream", {"mw-world", "mw-scene"}),
    "mw-play": ("client/play", {"mw-vault", "mw-vault-site", "mw-world", "mw-worldgen", "mw-save", "mw-fluidfield", "mw-player", "mw-stream", "mw-scene", "mw-machine", "mw-logistics", "mw-power", "mw-content", "mw-items", "mw-drops", "mw-vitals", "mw-diet", "glam"}),
    "mw-graphics": ("client/graphics", {
        "mw-scene", "wgpu", "egui-wgpu", "egui", "bytemuck", "glam", "pollster", "png",
    }),
    "mw-uipaint": ("client/uipaint", {"mw-ui", "mw-items", "egui", "png"}),
    "mw-desktop": ("client/desktop", {
        "mw-chat", "mw-audio", "mw-audio-out", "mw-map", "mw-scene", "mw-graphics", "mw-play", "mw-player", "mw-stream", "mw-world", "mw-uipaint", "mw-ui", "mw-items", "mw-machine-ui", "mw-telemetry", "egui", "egui-winit", "winit", "glam", "serde_json",
    }),
}
TEST_ONLY = {"mw-pathfind": {"mw-logistics"}, "mw-migrate": {"mw-world"}, "mw-factory": {"mw-industry"}, "mw-machine-ui": {"mw-power"}, "mw-stream": {"mw-worldgen"}, "mw-save": {"mw-worldgen"}}
CLIENT_RUNTIME = {"mw-graphics", "mw-desktop", "mw-stream", "mw-play", "mw-uipaint"}
CLIENT_ONLY = CLIENT_RUNTIME | {"mw-scene", "wgpu", "egui", "winit", "ash", "metal", "naga"}

# 文档欠账清单。名单内的包暂时允许 #![allow(missing_docs)]，补完文档后改为 warn 并从这里删除。
# 名单外的包不得用 allow 绕过 missing_docs。见 Issue 556。
DOC_DEBT = {
    "mw-bench", "mw-chronicle", "mw-claims", "mw-combat", "mw-content", "mw-core", "mw-crops",
    "mw-culture", "mw-diet", "mw-economy", "mw-endgame", "mw-endgame-grid", "mw-factory",
    "mw-fluidfield", "mw-gates", "mw-gear", "mw-genome", "mw-gridstore", "mw-husbandry",
    "mw-industry", "mw-items", "mw-logistics", "mw-machine", "mw-machine-ui", "mw-magic",
    "mw-migrate", "mw-oredist", "mw-pathfind", "mw-power", "mw-power-opt", "mw-reactor",
    "mw-rites", "mw-ruins", "mw-save", "mw-session", "mw-steward", "mw-structure", "mw-survey",
    "mw-telemetry", "mw-thermal", "mw-ui", "mw-vault", "mw-vault-site", "mw-wear", "mw-wire",
    "mw-world", "mw-worldgen",
}


def docs_lint_errors(name, lib_text):
    """名单外的包不得 allow 掉 missing_docs，名单内的包必须明确声明。"""
    allowed = "#![allow(missing_docs)]" in lib_text
    declared = allowed or "#![warn(missing_docs)]" in lib_text or "#![deny(missing_docs)]" in lib_text
    if allowed and name not in DOC_DEBT:
        return [f"crates/{name}/src/lib.rs 不在文档欠账清单内，不能 allow(missing_docs)"]
    if name in DOC_DEBT and not declared:
        return [f"crates/{name}/src/lib.rs 缺少 missing_docs 声明"]
    return []


def source_errors(path, data):
    # 把不同检出环境的换行统一。无末尾换行的最后一行也计入。
    data = data.replace(b"\r\n", b"\n")
    lines = len(data.splitlines())
    if lines > MAX_LINES or len(data) > MAX_BYTES:
        yield (f"{path} 有 {lines} 行、{len(data)} 字节，"
               f"上限为 {MAX_LINES} 行、{MAX_BYTES} 字节，请按职责拆分")
    if path.suffix == ".rs":
        yield from foundation.source_errors(path, data)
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
    error = foundation.layer_error(owner, owner, name, PACKAGES)
    if error:
        return error
    if name not in allowed:
        return f"{owner} 不允许依赖 {name} ({kind})"
    if name in PACKAGES:
        if not dep.get("path") or Path(dep["path"]).resolve() != root / PACKAGES[name][0]:
            return f"{owner} 必须从登记目录引用 {name}"
    elif dep.get("path") or not (dep.get("source") or "").startswith("registry+"):
        return f"{owner} 的外部依赖 {name} 不能替换为本地或远程源码目录"
    return None


def closest_directory(path, candidates):
    return max((p for p in candidates if path.is_relative_to(p)),
               key=lambda p: len(p.parts), default=None)


def package_errors(package, workspace, root):
    name = package["name"]
    manifest = Path(package["manifest_path"]).resolve()
    if name not in PACKAGES:
        yield f"{manifest} 未登记模块 {name}"
        return
    directory = root / PACKAGES[name][0]
    expected_workspace = closest_directory(directory, (root / w for w in WORKSPACES))
    if manifest != directory / "Cargo.toml" or workspace != expected_workspace:
        yield f"{manifest} 模块 {name} 的工作区或目录错误，应位于 {directory}"
    for target in package["targets"]:
        src = Path(target["src_path"]).resolve()
        # 场景包位于工作区根，不能借用下级独立包的源码作为自己的入口。
        if closest_directory(src, (root / p for p, _ in PACKAGES.values())) != directory:
            yield f"{manifest} 目标 {target['name']} 的入口位于模块之外"
    # 包括所有目标、可选、开发和构建依赖，不能只检查当前主机启用的功能。
    for dep in package["dependencies"]:
        error = dependency_error(name, dep, root)
        if error:
            yield f"{manifest} {error}"


def locked_errors(packages):
    # 锁文件只在有同名包时给依赖附加版本或来源。保留精确引用，避免串到别的版本。
    edges = {}
    for package in packages:
        name = package["name"]
        versioned = f"{name} {package['version']}"
        edges[name] = edges[versioned] = package.get("dependencies", [])
        if "source" in package:
            edges[f"{versioned} ({package['source']})"] = edges[name]
    roots = {p["name"] for p in packages if p["name"] in PACKAGES or
             p["name"] == foundation.RUNTIME or foundation.adapter(p["name"])}
    for owner in sorted(roots - CLIENT_RUNTIME):
        stack = [(owner, dep) for dep in edges[owner]]
        seen = set()
        while stack:
            parent, dep = stack.pop()
            name = dep.split()[0]
            # 锁文件合并了开发依赖。仅略过这两条非运行时边，直接类型由 metadata 另验。
            if owner == foundation.RUNTIME and (parent, name) in {
                ("mw-save", "mw-worldgen"), ("mw-migrate", "mw-world")
            } and name in TEST_ONLY.get(parent, set()):
                continue
            error = foundation.layer_error(owner, parent, name, PACKAGES)
            if error:
                yield error
                continue
            if dep in seen:
                continue
            seen.add(dep)
            if name in CLIENT_ONLY or name.startswith(("bevy_", "wgpu-", "egui-")):
                yield f"{owner} 的依赖树包含客户端运行或图形库 {name}"
            else:
                stack.extend((name, child) for child in edges.get(dep, []))


def workspace_errors(root, manifests):
    found = set()
    for workspace in WORKSPACES:
        folder = root / workspace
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
            if relative.parts[0] in {"apps", "crates", "network", "client", "demo", "tools"} or path.suffix.lower() in SOURCE:
                errors.append(f"{relative} 源码和模块目录不可使用符号链接")
            continue
        if path.name == "Cargo.toml":
            manifests.add(path)
        if path.suffix.lower() in SOURCE:
            count += 1
            errors.extend(source_errors(path.relative_to(ROOT), path.read_bytes()))
    errors.extend(workspace_errors(ROOT, manifests))
    for lib in sorted((ROOT / "crates").glob("*/src/lib.rs")):
        errors.extend(docs_lint_errors(lib.parent.parent.name, lib.read_text(encoding="utf-8")))
    for workspace in WORKSPACES:
        lock = ROOT / workspace / "Cargo.lock"
        with lock.open("rb") as file:
            errors.extend(f"{lock} {error}" for error in locked_errors(tomllib.load(file)["package"]))
    if errors:
        print("\n".join(errors), file=sys.stderr)
        return 1
    print(f"已检查 {count} 个源文件和 {len(WORKSPACES)} 个工作区的模块边界。")
    return 0


if __name__ == "__main__":
    sys.exit(main())
