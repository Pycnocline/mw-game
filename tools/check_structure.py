"""离线核对源文件规模、实际清单位置、直接依赖和锁定的客户端依赖。"""

import json
from pathlib import Path
import re
import subprocess
import sys
import tomllib

import foundation_rules as foundation
from wiring_rules import WIRING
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
    "mw-genome": ("crates/mw-genome", {"serde", "serde_json"}), "mw-individual": ("crates/mw-individual", {"mw-genome", "mw-items"}),
    "mw-power": ("crates/mw-power", set()),
    "mw-bridge": ("crates/mw-bridge", {"serde", "serde_json"}),
    "mw-power-opt": ("crates/mw-power-opt", {"mw-power"}),
    "mw-magic": ("crates/mw-magic", {"mw-power"}),
    "mw-reactor": ("crates/mw-reactor", set()),
    "mw-structure": ("crates/mw-structure", {"mw-world", "serde", "serde_json"}), "mw-enclosure": ("crates/mw-enclosure", {"mw-world"}), "mw-zone": ("crates/mw-zone", set()), "mw-ring": ("crates/mw-ring", set()), "mw-motion": ("crates/mw-motion", set()), "mw-space": ("crates/mw-space", {"mw-motion", "mw-ring"}), "mw-space-store": ("crates/mw-space-store", {"mw-save", "mw-world"}), "mw-space-walk": ("crates/mw-space-walk", {"glam", "mw-motion", "mw-player", "mw-ring", "mw-space", "mw-space-store", "mw-world"}), "mw-rack": ("crates/mw-rack", set()), "mw-rack-site": ("crates/mw-rack-site", {"mw-rack", "mw-world"}), "mw-plant-hall": ("crates/mw-plant-hall", {"mw-enclosure", "mw-world"}), "mw-plant-line": ("crates/mw-plant-line", {"mw-machine"}),
    "mw-oredist": ("crates/mw-oredist", {"mw-worldgen", "mw-fluidfield", "serde", "serde_json"}),
    "mw-machine": ("crates/mw-machine", {"mw-items", "mw-sandbox", "mw-power", "mw-world", "mw-logistics", "mw-save", "mw-payload", "mw-core", "serde", "serde_json"}),
    "mw-thermal": ("crates/mw-thermal", set()),
    "mw-industry": ("crates/mw-industry", {"mw-core"}),
    "mw-crops": ("crates/mw-crops", {"mw-genome", "serde", "serde_json"}),
    "mw-steward": ("crates/mw-steward", {"serde", "serde_json"}),
    "mw-filter": ("crates/mw-filter", set()), "mw-script": ("crates/mw-script", {"mw-filter", "mlua"}), "mw-program": ("crates/mw-program", {"mw-filter"}), "mw-controller": ("crates/mw-controller", {"mw-filter", "mw-logistics", "mw-program", "mw-world"}), "mw-logistics": ("crates/mw-logistics", {"mw-world", "mw-power", "mw-payload"}),
    "mw-pathfind": ("crates/mw-pathfind", set()),
    "mw-vault": ("crates/mw-vault", {"mw-items", "mw-world", "mw-worldgen", "serde_json", "mw-zone"}),
    "mw-sandbox": ("crates/mw-sandbox", {"mw-items", "mw-world"}), "mw-signal": ("crates/mw-signal", set()), "mw-casting": ("crates/mw-casting", {"mw-save"}), "mw-circuit": ("crates/mw-circuit", {"mw-sandbox", "mw-save", "mw-signal", "mw-world"}),
    "mw-culture": ("crates/mw-culture", {"mw-genome", "serde", "serde_json"}),
    "mw-console": ("crates/mw-console", {"serde", "serde_json"}),
    "mw-endgame": ("crates/mw-endgame", set()),
    "mw-gates": ("crates/mw-gates", set()),
    "mw-endgame-grid": ("crates/mw-endgame-grid", {"mw-endgame", "mw-power"}),
    "mw-vault-site": ("crates/mw-vault-site", {"mw-vault", "mw-world"}), "mw-vault-host": ("crates/mw-vault-host", {"mw-rack", "mw-rack-site", "mw-factory-host", "mw-items", "mw-machine", "mw-mod-containers", "mw-mod-vault", "mw-power", "mw-save", "mw-vault", "mw-vault-site", "mw-world"}),
    "mw-survey": ("crates/mw-survey", {"mw-save"}),
    "mw-husbandry": ("crates/mw-husbandry", {"mw-genome", "serde", "serde_json"}),
    "mw-console-series": ("crates/mw-console-series", set()),
    "mw-items": ("crates/mw-items", {"mw-gear", "mw-payload", "serde", "serde_json"}),
    "mw-payload": ("crates/mw-payload", set()),
    "mw-drops": ("crates/mw-drops", set()),
    "mw-board": ("crates/mw-board", {"serde", "serde_json"}),
    "mw-diet": ("crates/mw-diet", {"serde", "serde_json"}),
    "mw-gear": ("crates/mw-gear", {"serde", "serde_json"}),
    "mw-research": ("crates/mw-research", set()),
    "mw-keymap": ("crates/mw-keymap", set()), "mw-lab": ("crates/mw-lab", set()), "mw-lab-framegen": ("client/lab/framegen", {"mw-graphics", "wgpu", "bytemuck"}), "mw-lab-horizon": ("client/lab/horizon", {"mw-graphics", "wgpu", "bytemuck", "glam"}), "mw-lab-occlusion": ("client/lab/occlusion", {"mw-graphics", "wgpu", "bytemuck"}), "mw-lab-radiance": ("client/lab/radiance", {"mw-graphics", "wgpu", "bytemuck", "glam"}), "mw-ui": ("crates/mw-ui", {"mw-core", "mw-filter", "mw-items", "mw-keymap", "serde", "serde_json"}),
    "mw-rites": ("crates/mw-rites", {"serde", "serde_json"}),
    "mw-world": ("crates/mw-world", set()),
    "mw-chronicle": ("crates/mw-chronicle", {"serde"}),
    "mw-wire": ("crates/mw-wire", {"mw-world"}),
    "mw-worldgen": ("crates/mw-worldgen", {"mw-world", "mw-fluidfield"}),
    "mw-ruins": ("crates/mw-ruins", {"mw-world", "mw-worldgen"}), "mw-expedition": ("crates/mw-expedition", {"mw-world", "mw-worldgen"}),
    "mw-save": ("crates/mw-save", {"mw-world"}),
    "mw-console-auth": ("crates/mw-console-auth", {"serde", "serde_json", "sha2"}),
    "mw-migrate": ("crates/mw-migrate", {"mw-save"}),
    "mw-fluidfield": ("crates/mw-fluidfield", {"mw-save"}),
    "mw-gridstore": ("crates/mw-gridstore", set()),
    "mw-content": ("crates/mw-content", {"mw-sandbox", "mw-vault", "mw-machine", "mw-items", "mw-world", "mw-power", "serde", "serde_json"}),
    "mw-claims": ("crates/mw-claims", {"mw-world", "serde", "serde_json"}),
    "mw-machine-ui": ("crates/mw-machine-ui", {"mw-machine", "mw-logistics", "mw-items", "mw-ui"}),
    "mw-combat": ("crates/mw-combat", {"serde", "serde_json"}),
    "mw-telemetry": ("crates/mw-telemetry", {"serde_json", "mw-trace"}), "mw-trace": ("crates/mw-trace", set()), "mw-trace-model": ("crates/mw-trace-model", {"mw-trace"}),
    "mw-crashdump": ("crates/mw-crashdump", {"minidump-writer", "libc"}),
    "mw-console-alerts": ("crates/mw-console-alerts", {"serde", "serde_json"}),
    "mw-bench": ("crates/mw-bench", {"mw-core", "serde_json"}),
    "mw-mcp": ("apps/mw-mcp", {"mw-telemetry", "serde_json"}), "mw-console-server": ("apps/mw-console-server", {"mw-console-gateway"}), "mw-console-gateway": ("crates/mw-console-gateway", {"mw-camera", "mw-console", "mw-console-auth", "mw-map", "mw-maptile", "serde_json", "getrandom"}),
    "mw-wear": ("crates/mw-wear", {"serde", "serde_json"}),
    "mw-simulator": ("apps/mw-simulator", {"mw-core", "mw-industry", "serde", "serde_json"}), "mw-wiki": ("apps/mw-wiki", {"mw-items", "mw-packs", "mw-runtime", "mw-sandbox", "serde_json"}),
    "mw-session": ("crates/mw-session", set()),
    "mw-journal": ("crates/mw-journal", set()),
    "mw-player-store": ("crates/mw-player-store", {"mw-items", "mw-save", "mw-session"}), "mw-player-db": ("crates/mw-player-db", {"mw-player-store", "mw-save", "rusqlite"}),
    "mw-demo": ("apps/mw-demo", {"mw-machine", "serde", "serde_json"}),
    "mw-economy": ("crates/mw-economy", {"serde", "serde_json"}),
    "mw-runtime": ("crates/mw-runtime", {"mw-save", "mw-migrate", "mw-telemetry", "rayon"}),
    "mw-rehearsal": ("crates/mw-rehearsal", {"mw-content", "mw-factory-host", "mw-items", "mw-machine", "mw-mod-logistics", "mw-packs", "mw-runtime", "mw-sandbox", "mw-save", "mw-world"}), "mw-rehearsal-web": ("apps/mw-rehearsal-web", {"mw-rehearsal", "serde_json"}), **WIRING,
    "mw-scene": ("client", {"mw-machine", "mw-player", "mw-world", "glam", "serde", "serde_json"}),
    "mw-player": ("crates/mw-player", {"glam", "mw-world"}), "mw-transport": ("crates/mw-transport", {"glam", "mw-player"}),
    "mw-chat": ("client/chat", {"mw-core"}),
    "mw-camera": ("crates/mw-camera", set()), "mw-command": ("crates/mw-command", {"glam"}), "mw-crew": ("crates/mw-crew", {"glam", "mw-command"}), "mw-construct": ("crates/mw-construct", {"mw-structure", "mw-world"}), "mw-map": ("crates/mw-map", set()), "mw-seed-preview": ("apps/mw-seed-preview", {"mw-map", "mw-map-world", "mw-maptile", "mw-world", "mw-worldgen"}), "mw-map-world": ("crates/mw-map-world", {"mw-map", "mw-world"}), "mw-maptile": ("crates/mw-maptile", {"mw-map"}),
    "mw-hudlayout": ("client/hudlayout", set()), "mw-vitals": ("crates/mw-vitals", set()),
    "mw-audio": ("client/audio", set()),
    "mw-audio-out": ("client/audio-out", {"mw-audio", "rodio"}),
    "mw-stream": ("client/stream", {"mw-world", "mw-scene", "mw-trace"}),
    "mw-showcase": ("client/showcase", {"mw-fluidfield", "mw-items", "mw-runtime", "mw-play", "mw-player", "mw-stream", "mw-scene", "mw-world", "mw-worldgen", "glam"}),
    "mw-graphics": ("client/graphics", {"mw-scene", "wgpu", "wgpu-ffx", "ash", "libloading", "objc2", "objc2-foundation", "objc2-metal", "egui-wgpu", "egui", "bytemuck", "glam", "pollster", "png"}),
    "mw-uipaint": ("client/uipaint", {"mw-keymap", "mw-ui", "mw-items", "egui", "png"}),
    "mw-inspector": ("client/inspector", {"egui", "egui-winit", "glam", "mw-graphics", "mw-scene", "mw-telemetry", "mw-trace-model", "serde_json", "winit"}), "mw-net": ("client/net", {"mw-network", "mw-session", "mw-world", "tokio"}),
    "mw-desktop": ("client/desktop", {
        "egui", "egui-winit", "glam", "mw-audio",
        "mw-audio-out", "mw-chat", "mw-graphics", "mw-hudlayout", "mw-items",
        "mw-machine-ui", "mw-map", "mw-map-world", "mw-console-gateway", "mw-mod-claims", "mw-mod-waypoints", "mw-net", "mw-play",
        "mw-player", "mw-runtime", "mw-save", "mw-scene",
        "mw-stream", "mw-telemetry", "mw-command", "mw-crew", "mw-crashdump", "mw-keymap", "mw-lab", "mw-lab-framegen", "mw-lab-horizon", "mw-lab-occlusion", "mw-lab-radiance", "mw-ui", "mw-uipaint",
        "mw-world", "serde_json", "winit", "gilrs",
    }),
}
TEST_ONLY = {"mw-player": {"mw-ring", "mw-space"}, "mw-lab-framegen": {"mw-scene", "egui", "glam", "png"}, "mw-headless": {"mw-factory-host", "mw-logistics", "mw-signal", "mw-zone"}, "mw-ruins": {"serde_json"}, "mw-mod-worldext": {"serde_json"}, "mw-endgame": {"mw-content", "serde_json"}, "mw-magic": {"mw-content", "serde_json"}, "mw-thermal": {"mw-content"}, "mw-power": {"mw-content"}, "mw-structure": {"mw-content"}, "mw-reactor": {"mw-content"}, "mw-player-store": {"mw-world"}, "mw-player-db": {"mw-items", "mw-session", "mw-world"}, "mw-pathfind": {"mw-logistics"}, "mw-migrate": {"mw-world"}, "mw-machine": {"mw-industry"}, "mw-factory-host": {"mw-content", "mw-mod-research"}, "mw-rehearsal": {"mw-logistics", "mw-mod-structure"}, "mw-desktop": {"mw-rehearsal"}, "mw-machine-ui": {"mw-power", "mw-sandbox"},
             "mw-ui": {"mw-sandbox"}, "mw-uipaint": {"mw-sandbox"}, "mw-stream": {"mw-worldgen"}, "mw-save": {"mw-worldgen"},
             "mw-net": {"glam", "mw-play", "mw-save", "mw-scene", "mw-stream", "tempfile"}}
CLIENT_RUNTIME = {"mw-graphics", "mw-inspector", "mw-lab-framegen", "mw-lab-horizon", "mw-lab-occlusion", "mw-lab-radiance", "mw-desktop", "mw-net", "mw-stream", "mw-play", "mw-uipaint", "mw-showcase"}
CLIENT_ONLY = CLIENT_RUNTIME | {"mw-scene"}

# 文档欠账清单。名单内的包暂时允许 #![allow(missing_docs)]，补完改为 warn 并删除。名单外不得绕过检查。见 Issue 556。
DOC_DEBT = {
    "mw-bench", "mw-chronicle", "mw-claims", "mw-combat", "mw-content", "mw-core", "mw-crops",
    "mw-culture", "mw-diet", "mw-economy", "mw-endgame", "mw-endgame-grid",
    "mw-fluidfield", "mw-gates", "mw-gear", "mw-genome", "mw-gridstore", "mw-husbandry",
    "mw-industry", "mw-items", "mw-logistics", "mw-machine", "mw-machine-ui", "mw-magic",
    "mw-migrate", "mw-oredist", "mw-pathfind", "mw-power", "mw-power-opt", "mw-reactor",
    "mw-rites", "mw-ruins", "mw-expedition", "mw-save", "mw-session", "mw-steward", "mw-structure", "mw-survey",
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


def locked_edges(packages):
    """短引用只匹配唯一包。同名同版本时，无来源的完整引用指向本地包。"""
    short, exact = {}, {}
    for package in packages:
        name = package["name"]
        versioned = f"{name} {package['version']}"
        deps = package.get("dependencies", [])
        for key in (name, versioned):
            short[key] = None if key in short else deps
        source = package.get("source")
        exact[f"{versioned} ({source})" if source else versioned] = deps
    return short | exact


def locked_errors(packages):
    edges = locked_edges(packages)
    # 按本地包自身的边起步，外部同名包不能替换根节点。
    for package in packages:
        owner = package["name"]
        if "source" in package or owner in CLIENT_RUNTIME:
            continue
        if owner not in PACKAGES and owner != foundation.RUNTIME and not foundation.adapter(owner):
            continue
        stack = [(owner, dep) for dep in package.get("dependencies", [])]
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
            children = edges.get(dep, [])
            if children is None:
                yield f"{owner} 经 {parent} 的锁文件引用 {dep} 不唯一，请补全版本或来源"
            elif name in CLIENT_ONLY or foundation.graphics(name):
                yield f"{owner} 的依赖树包含客户端运行或图形库 {name}"
            else:
                stack.extend((name, child) for child in children)


def workspace_errors(root, manifests):
    found = set()
    for workspace in WORKSPACES:
        output = subprocess.check_output([
            "cargo", "metadata", "--format-version=1", "--no-deps", "--offline", "--locked",
            "--manifest-path", workspace / "Cargo.toml",
        ], cwd=root)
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
