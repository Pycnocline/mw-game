"""底座分层与规则库源码检查。清单白名单仍由 check_structure 统一管理。"""

import re


RUNTIME = "mw-runtime"
RUNTIME_SUPPORT = {"mw-save", "mw-migrate", "mw-telemetry"}
INFRASTRUCTURE = RUNTIME_SUPPORT | {"mw-bench", "mw-session"}
TIMING_TOOLS = {"mw-telemetry", "mw-bench"}
ASYNC_RUNTIME = {"tokio", "async-std", "smol", "glommio", "async-executor", "monoio"}


def adapter(name):
    return name.startswith("mw-mod-")


def library(name, packages):
    directory = packages.get(name, ("",))[0]
    return directory.startswith("crates/") and name != RUNTIME and not adapter(name)


def layer_error(owner, parent, name, packages):
    """检查从 owner 出发、经 parent 到达 name 的边。直接依赖的 parent 即 owner。"""
    if library(owner, packages) and (name == RUNTIME or adapter(name)):
        return f"{owner} 的依赖树不能包含底座或接线模块 {name}"
    if adapter(owner):
        if adapter(name):
            return f"{owner} 不得经 {parent} 引用接线模块 {name}"
        if parent == owner and name.startswith("mw-") and name != RUNTIME:
            if not library(name, packages) or name in INFRASTRUCTURE:
                return f"{owner} 不能直接依赖 {name}，请经底座接口接入"
    if owner == RUNTIME:
        if name in ASYNC_RUNTIME or name.startswith(("tokio-", "async-std-")):
            return f"{owner} 的依赖树不能包含异步运行时 {name}"
        if name.startswith("mw-") and name not in RUNTIME_SUPPORT:
            # 仅允许存储层在已有边上使用区块类型，不开放对世界逻辑的通用访问。
            if (parent, name) != ("mw-save", "mw-world"):
                return f"{owner} 不得经 {parent} 依赖 {name}"
    return None


# 跳过文字和嵌套注释。保留标点边界，避免注释把相邻的测试、正式代码混成一项。
_LITERAL = re.compile(
    r'//[^\n]*|/\*|(?:br|cr|r)(\#*)"(?s:.*?)"\1|"(?:\\.|[^"\\])*"|'
    r"'(?:\\.|[^'\\\n])'"
)
_COMMENT = re.compile(r"/\*|\*/")
_TEST = re.compile(
    r"#\s*\[\s*(?:test|cfg\s*\(\s*test\s*\))\s*\]"
    r"(?:\s*#\s*\[[^\]]*\])*\s*(?:pub(?:\([^)]*\))?\s+)?"
    r"(?:(?:async|unsafe|const)\s+)*(?:fn|mod)\b[^;{}]*\{"
)
_FORBIDDEN = re.compile(
    r"\b(?:thread\s*::\s*spawn|(?:Instant|SystemTime)\s*::\s*now)\b"
)


def without_literals(text):
    start = 0
    while match := _LITERAL.search(text, start):
        yield text[start:match.start()]
        yield " "
        start = match.end()
        if match[0] == "/*":
            depth = 1
            for token in _COMMENT.finditer(text, start):
                depth += 1 if token[0] == "/*" else -1
                if depth == 0:
                    start = token.end()
                    break
            else:
                return
    yield text[start:]


def production(text):
    """只跳过测试专用文件和明确受测试属性保护的内联项，保留其后的正式代码。"""
    code = "".join(without_literals(text))
    if re.match(r"\s*#!\s*\[\s*cfg\s*\(\s*test\s*\)\s*\]", code):
        return
    start = 0
    while match := _TEST.search(code, start):
        yield code[start:match.start()]
        depth = 1
        for pos in range(match.end(), len(code)):
            depth += (code[pos] == "{") - (code[pos] == "}")
            if depth == 0:
                start = pos + 1
                break
        else:
            return
    yield code[start:]


def source_errors(path, data):
    parts = path.parts
    if len(parts) < 3 or parts[0] != "crates" or not parts[1].startswith("mw-"):
        return
    owner = parts[1]
    if parts[2] == "tests" or owner in TIMING_TOOLS or owner == RUNTIME or adapter(owner):
        return
    for code in production(data.decode("utf-8")):
        for match in _FORBIDDEN.finditer(code):
            yield f"{path} 规则不应调用 {match[0]}，由宿主传入游戏时间和调度任务"
