"""底座分层与规则库源码检查。清单白名单仍由 check_structure 统一管理。"""

from rust_rules import forbidden_paths


# 同时检查锁文件中的间接依赖，防止通过共享库把默认玩法带回数据层。
DATA_ROOTS = {"mw-world", "mw-worldgen", "mw-items"}
EXTENSIONS = {"mw-machine", "mw-logistics", "mw-power", "mw-vault", "mw-vault-site", "mw-content"}
RUNTIME = "mw-runtime"
# 编排层：可依赖底座、接线模块与规则库，自身不得被接线模块或规则库引用。
ORCHESTRATION = {"mw-actions", "mw-packs", "mw-factory-host", "mw-vault-host", "mw-rehearsal"}
# 叠在其他编排层之上的只有两处：离线预演把工厂宿主整个搬到浏览器，库网订单要给工厂机器送料。
STACKED = {"mw-rehearsal": {"mw-factory-host", "mw-packs"}, "mw-vault-host": {"mw-factory-host"}}
RUNTIME_SUPPORT = {"mw-coord", "mw-save", "mw-migrate", "mw-telemetry"}
HOST_SERVICES = {"mw-bench", "mw-session", "mw-console-gateway"}
TIMING_TOOLS = {"mw-telemetry", "mw-trace", "mw-bench"}
ASYNC_RUNTIME = {"tokio", "async-std", "smol", "glommio", "async-executor", "monoio"}
GRAPHICS = {"ash", "bevy", "egui", "glow", "glutin", "metal", "naga", "softbuffer", "wgpu", "winit"}
GRAPHICS_PREFIXES = ("bevy_", "egui-", "egui_", "glutin-", "glutin_", "wgpu-", "winit-")


def adapter(name):
    return name.startswith("mw-mod-")


def orchestrator(name):
    return name in ORCHESTRATION


def library(name, packages):
    directory = packages.get(name, ("",))[0]
    return (directory.startswith("crates/") and name != RUNTIME
            and not adapter(name) and not orchestrator(name))


def graphics(name):
    return name in GRAPHICS or name.startswith(GRAPHICS_PREFIXES)


def layer_error(owner, parent, name, packages):
    """检查从 owner 出发、经 parent 到达 name 的边。直接依赖的 parent 即 owner。"""
    if ((owner in DATA_ROOTS and name == "mw-sandbox")
            or ((owner in DATA_ROOTS or owner == "mw-sandbox") and name in EXTENSIONS)):
        return f"{owner} 不得经 {parent} 引入内容包 {name}"
    if orchestrator(owner):
        if name in STACKED.get(owner, ()):
            return None
        # 编排层是接线模块之上的一层：底座、接线模块、规则库都可达，宿主与客户端不可达。
        if name.startswith("mw-") and name != RUNTIME and not adapter(name):
            if not library(name, packages) or name in HOST_SERVICES:
                return f"{owner} 不得经 {parent} 引用宿主或未登记模块 {name}"
        return None
    if library(owner, packages) and (name == RUNTIME or adapter(name) or orchestrator(name)):
        return f"{owner} 的依赖树不能包含底座或接线模块 {name}"
    if adapter(owner):
        if adapter(name):
            return f"{owner} 不得经 {parent} 引用接线模块 {name}"
        if name.startswith("mw-") and name != RUNTIME:
            if not library(name, packages) or name in HOST_SERVICES:
                return f"{owner} 不得经 {parent} 引用宿主或未登记模块 {name}"
            if parent == owner and name in RUNTIME_SUPPORT:
                return f"{owner} 不能直接依赖 {name}，请经底座接口接入"
    if owner == RUNTIME:
        if graphics(name):
            return f"{owner} 的依赖树不能包含窗口或图形库 {name}"
        if name in ASYNC_RUNTIME or name.startswith(("tokio-", "async-std-")):
            return f"{owner} 的依赖树不能包含异步运行时 {name}"
        if name.startswith("mw-") and name not in RUNTIME_SUPPORT:
            # 仅允许存储层在已有边上使用区块类型，不开放对世界逻辑的通用访问；录制只经遥测引入。
            if (parent, name) not in {("mw-save", "mw-world"), ("mw-telemetry", "mw-trace")}:
                return f"{owner} 不得经 {parent} 依赖 {name}"
    return None


def source_errors(path, data):
    parts = path.parts
    if len(parts) < 3 or parts[0] != "crates" or not parts[1].startswith("mw-"):
        return
    owner = parts[1]
    # 网页网关自带网络线程与墙钟，是宿主服务，不是规则库。
    if parts[2] == "tests" or owner == RUNTIME or adapter(owner) or owner == "mw-console-gateway":
        return
    for call in forbidden_paths(data.decode("utf-8"), allow_clock=owner in TIMING_TOOLS):
        yield f"{path} 规则不应调用 {call}，由宿主传入游戏时间和调度任务"
