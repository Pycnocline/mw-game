"""检查规则源码中的线程与墙钟引用。仅分析单个文件内的显式路径与导入。"""

import re


# 跳过文字和嵌套注释。保留标点边界，避免注释把相邻的测试、正式代码混成一项。
_LITERAL = re.compile(
    r'//[^\n]*|/\*|(?:br|cr|r)(\#*)"(?s:.*?)"\1|"(?:\\.|[^"\\])*"|'
    r"'(?:\\.|[^'\\\n])'"
)
_COMMENT = re.compile(r"/\*|\*/")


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


def _groups(text):
    """括号包成以左括号开头的元组，作用域与测试项不会越过同级边界。"""
    stack = [[]]
    for token in re.findall(r"r#\w+|\w+|::|\S", "".join(without_literals(text))):
        if token in ("(", "[", "{"):
            stack.append([token])
        elif token in (")", "]", "}") and len(stack) > 1:
            group = tuple(stack.pop())
            stack[-1].append(group)
        else:
            stack[-1].append(token.removeprefix("r#"))
    return stack[0]


_TEST_CFG = ("[", "cfg", ("(", "test"))


def _production(tokens):
    """只排除明确的测试属性。外部模块声明或导入在分号处结束。"""
    i = 0
    while i < len(tokens):
        if tokens[i] == "#":
            if tuple(tokens[i + 1:i + 3]) == ("!", _TEST_CFG):
                return
            if i + 1 < len(tokens) and tokens[i + 1] in (_TEST_CFG, ("[", "test")):
                i += 2
                while i < len(tokens):
                    token = tokens[i]
                    i += 1
                    if token == ";" or isinstance(token, tuple) and token[0] == "{":
                        break
                continue
        yield tokens[i]
        i += 1


def _imports(tokens, prefix=()):
    """展开嵌套导入，返回路径与当前作用域内的名字。"""
    path = list(prefix)
    alias = None
    for token in (*tokens, ","):
        if token == ",":
            if path:
                yield tuple(path), alias or path[-1]
            path = list(prefix)
            alias = None
        elif isinstance(token, tuple):
            if token[0] == "{":
                yield from _imports(token[1:], path)
            path = []
        elif token == "as":
            alias = ""
        elif alias == "":
            alias = token
        elif token not in ("::", "self"):
            path.append(token)


def _scan(tokens, inherited):
    # 同一作用域中的 use 也对写在它之前的函数生效。先收集本层导入，再进入子块。
    aliases = inherited.copy()
    imports = []
    body = []
    i = 0
    while i < len(tokens):
        if tokens[i] != "use" or tokens[i + 1:i + 2] == ["<"]:
            body.append(tokens[i])
            i += 1
            continue
        end = i + 1
        while end < len(tokens) and tokens[end] != ";":
            end += 1
        imports.extend(_imports(tokens[i + 1:end]))
        i = end + 1

    for path, name in imports:
        if name != "_":
            aliases[name] = path[-1]
    for path, _ in imports:
        if len(path) >= 2 and path[-1] in ("spawn", "scope"):
            owner = aliases.get(path[-2], path[-2]) if len(path) == 2 else path[-2]
            if owner == "thread":
                yield f"thread::{path[-1]}"

    for i, token in enumerate(body):
        if isinstance(token, tuple):
            yield from _scan(list(_production(token[1:])), aliases)
        elif i >= 2 and token in ("now", "spawn", "scope") and body[i - 1] == "::":
            # 兼容 <std::time::Instant>::now() 等类型限定路径。
            j = i - 3 if body[i - 2] == ">" else i - 2
            if j < 0 or not isinstance(body[j], str):
                continue
            owner = body[j]
            if j == 0 or body[j - 1] != "::":
                owner = aliases.get(owner, owner)
            if token == "now" and owner in ("Instant", "SystemTime"):
                yield owner + "::now"
            if token in ("spawn", "scope") and owner == "thread":
                yield f"thread::{token}"


def forbidden_paths(text, *, allow_clock):
    if "spawn" not in text and "scope" not in text and (allow_clock or "now" not in text):
        return
    for call in _scan(list(_production(_groups(text))), {}):
        if not allow_clock or call in ("thread::spawn", "thread::scope"):
            yield call
