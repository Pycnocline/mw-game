"""检查项目文本和提交材料。规则只保存规范化长度与摘要。"""

import argparse
from concurrent.futures import ProcessPoolExecutor
from functools import lru_cache, partial
from itertools import islice
import hashlib
import html
import json
from pathlib import Path
import re
import sys
import unicodedata
from urllib.parse import unquote

from project_files import ROOT, WORKSPACES, entries

RULES = ROOT / "tools/name-rules.sha256"
# 致谢名单是唯一可以写第三方名称的文件（维护者批准的命名豁免）。其他文件和提交材料照常检查。
CREDITS = ROOT / "CREDITS.md"
# 随游戏分发的许可证全文，必须保留原署名与地址，由 tools/gen_licenses.py 生成。
LICENSES = ROOT / "THIRD_PARTY_LICENSES.txt"


def read_rules(path):
    rules = {}
    for entry in path.read_text(encoding="ascii").splitlines():
        length, digest = entry.split()
        if int(length) < 2 or len(bytes.fromhex(digest)) != 32:
            raise ValueError("无效的命名规则")
        rules.setdefault(int(length), set()).add(digest)
    if not rules:
        raise ValueError("命名规则为空")
    return rules


def normalize(line):
    if line.isascii() and "%" not in line and "&" not in line:
        return line.casefold()
    text = unicodedata.normalize("NFKC", html.unescape(unquote(line))).casefold()
    return "".join(c for c in text if unicodedata.category(c) != "Cf")


def fingerprint(word):
    return hashlib.sha256(word.encode()).hexdigest()


def matches(line, rules):
    line = normalize(line)
    positions = [i for i, char in enumerate(line) if char.isalnum()]
    word = "".join(line[i] for i in positions)
    for length, digests in rules.items():
        for start in range(len(word) - length + 1):
            token = word[start:start + length]
            # 短缩写只识别独立的词，避免误报长标识符。
            if length <= 3 and token.isascii():
                left, right = positions[start], positions[start + length - 1] + 1
                if left and line[left - 1].isascii() and line[left - 1].isalnum():
                    continue
                if right < len(line) and line[right].isascii() and line[right].isalnum():
                    continue
            if fingerprint(token) in digests:
                return True
    return False


def findings(label, text, match):
    for number, line in enumerate(text.splitlines(), 1):
        if match(line):
            yield f"{label} 第 {number} 行需复核独立命名"


def report(messages):
    count = 0
    for message in messages:
        print(message, file=sys.stderr)
        count += 1
    return count


def check(label, text, rules):
    return report(findings(label, text, partial(matches, rules=rules)))


# Windows 把这些名字当设备，带什么扩展名都一样。
WINDOWS_RESERVED = re.compile(r"(?:con|prn|aux|nul|com[1-9]|lpt[1-9])(?:\..*)?", re.IGNORECASE)


def project_files():
    # 分离工作树的根目录含有指向本机管理目录的 .git 文件。
    return (path for path in entries(ROOT) if path != ROOT / ".git" and not path.is_symlink())


def inspect_files(paths, *, root, rules):
    # 缓存只限本批次内相同规则的重复行，仍逐次报告每个命中文件、行号。
    match = lru_cache(maxsize=16384)(partial(matches, rules=rules))
    messages = []
    for path in paths:
        name = path.relative_to(root)
        # 只豁免自动化目录的首段、根目录的固定工具入口名。正文仍检查。
        label = name.as_posix()
        automation = fingerprint(name.parts[0]) == "bdcc6a2a85f645f62724fe8dafbf0581cb0c1d65f6a76cb2985a9172e31a473c"
        if automation:
            label = name.relative_to(name.parts[0]).as_posix()
        if fingerprint(label) == "6ebdb617a8104a7756d0cf36578ab01103dc9f07e4dc6feb751296b9c402faf7":
            label = "工具入口"
        if WINDOWS_RESERVED.fullmatch(path.name):
            messages.append(f"{name.as_posix()} 用了系统保留的设备名，Windows 上检不出来，请改名")
        if match(label):
            messages.append("文件路径需复核独立命名，路径摘要 " + fingerprint(label)[:12])
            label = "上述文件"
        if path in (RULES, CREDITS, LICENSES) or (name.parent in WORKSPACES and name.name == "Cargo.lock"):
            continue
        try:
            text = path.read_text(encoding="utf-8")
        except UnicodeDecodeError:
            continue
        if automation and label == "workflows/naming.yml":
            text = re.sub(r"\$[A-Z]+_EVENT_(?:NAME|PATH)\b", "", text)
            # 并发组只引用事件名、分支引用、运行号和工作流名。
            text = re.sub(r"\$\{\{[^}]*\b[a-z]+\.(?:ref|workflow|event_name|run_id)\b[^}]*\}\}", "", text)
        elif automation and label.startswith("workflows/"):
            # 工作流只豁免运行器预置的令牌、提交号、分支引用、工作流名、事件名、运行号等上下文引用（用于缓存键与并发组）和 $XXXX_ 开头的变量，其余正文仍检查。
            text = re.sub(r"\$\{\{[^}]*\b[a-z]+\.(?:token|sha|ref|workflow|event_name|run_id)\b[^}]*\}\}|\$\{?[A-Z]+_[A-Z]+\b", "", text)
            # 运行结束事件与仓库名是平台固定的字段名。
            text = re.sub(r"\b[a-z]+\.(?:event\.workflow_run\.\w+|repository(?:_owner)?)\b", "", text)
        messages.extend(findings(label, text, match))
    return messages


def project(rules, jobs=1):
    paths = project_files()
    batches = iter(lambda: tuple(islice(paths, 32)), ())
    inspect = partial(inspect_files, root=ROOT, rules=rules)
    if jobs == 1:
        return sum(report(inspect(batch)) for batch in batches)
    # map 按原路径顺序返回，子进程异常也会传回主进程。
    with ProcessPoolExecutor(max_workers=jobs) as pool:
        return sum(report(batch) for batch in pool.map(inspect, batches))


# 与命名规则一样只存摘要。署名目标是完整的工具名或 Markdown 链接，
# 会话前缀包含字段名、域名、路径及编号前的下划线。按原文 casefold 后计算。
TOOL_CREDITS = frozenset({
    "a625159d18da57180b7215e56c4ca20cabf8bcd9b7030c8c460aeed7b5588c6c",
    "c7458d52788846fabbd410c7704bc20b2d4f2ff7a3157c0158f620e8cc3ac20a",
    "fd582a28843da31a57cde48ba9de2eb0700918e4b56af8d92dca50d4164eddde",
    "57de4cf40144bdf7d00010f2f5557a7d642c2b9705309bfade167dd313e2ca93",
    "6ac782e417f979b44dfab7c7b67320d06b8d46e0472acfa2e4959189ffd489ab",
})
SESSION_PREFIXES = frozenset({
    "605dbb85928b1b0f8bfac720634613de1ed9c3eb6ee1fba0bc7140b89dd5d05f",
    "0cf9abbf12f864ed555373d37da897fb30bde4b914306f6c5459f16713c0985f",
})
# 评论和 PR 正文末尾允许单独一行会话链接，其前缀同样只存摘要。
BODY_SESSION_PREFIXES = frozenset({
    "4924e02fbdf587e8ea5a073561ab806f4b2006f47281b85e82a7a03596c2accb",
})
# 自动化分支的固定首段，只存摘要。首段之后的部分仍按命名规则检查。
AUTOMATION_BRANCH = "c857d09db23e6822e3600bc06ad8d58f92ed62bc8efd81c753f77048662cb97d"
# 首行元数据键与第二行项目地址前缀的组合摘要，不记录用户和会话编号。
REQUEST_HEADER = "e406a1adf423436cd3a746cdf9b252bb12b2c5934bc1c9b1c3213e49a719fe5c"


def request_header(first, second):
    meta = re.fullmatch(r'(.+)"[A-Za-z0-9-]{1,39}"} -->', first)
    link = re.fullmatch(
        r"_Requested by \*\*[^*\[\]<>]{1,128}\*\* · \[project thread\]"
        r"\((https://[^?()\s]+/)chan_[A-Za-z0-9]+\?thread=cmsg_[A-Za-z0-9]+\)_",
        second,
    )
    return bool(meta and link and fingerprint(meta[1] + "\n" + link[1]) == REQUEST_HEADER)


def tool_credit(line):
    if line.startswith("_") and line.endswith("_"):
        line = line[1:-1]
    match = re.fullmatch(r"(?:🤖\s*)?generated\s+(?:with|by)\s+(.+)", line.casefold())
    return bool(match and fingerprint(match[1]) in TOOL_CREDITS)


def session_credit(line, prefixes):
    prefix, sep, identifier = line.rpartition("_")
    return bool(sep and fingerprint((prefix + sep).casefold()) in prefixes
                and re.fullmatch(r"[A-Za-z0-9-]+", identifier))


def commit_credit(line):
    if re.fullmatch(
        r"(?:co-authored-by|signed-off-by):\s+[^\s<>](?:[^<>]*[^\s<>])?\s+<[^<>\s@]+@[^<>\s@]+>",
        line, re.I,
    ):
        return True
    return session_credit(line, SESSION_PREFIXES)


def without_credits(text, *, commit=False):
    """只略过协作署名。保留正文的原始行号和提交标题。"""
    lines = text.splitlines(keepends=True)
    start = next((i for i, line in enumerate(lines) if line.strip()), len(lines))
    if commit:
        start += 1
        while start < len(lines) and not lines[start].strip():
            start += 1
    if len(lines) >= start + 2 and request_header(lines[start].strip(), lines[start + 1].strip()):
        lines[start:start + 2] = ["\n", "\n"]
    # 其他提交尾部字段保持原文，不能因它们紧跟在共同作者之后而漏查。
    removed = False
    for i in reversed(range(start, len(lines))):
        line = lines[i].strip()
        if not line:
            continue
        if tool_credit(line) or session_credit(line, BODY_SESSION_PREFIXES) or (commit and commit_credit(line)):
            lines[i] = "\n"
            removed = True
        elif removed and (bool(re.fullmatch(r"-{3,}", line)) if commit else line == "---"):
            # 署名尾注前可以有一条单独的分隔线（会话链接、分隔线、工具署名）。
            # 压缩合并在最后一条子提交和共同作者之间插入一串短横线。
            lines[i] = "\n"
        elif not (commit and re.fullmatch(r"[A-Za-z][\w-]*:\s+.+", line)):
            break
    if commit:
        # 压缩合并的提交信息把各子提交的尾注留在中间：只略过后面紧跟下一条子提交（以“* ”开头）的署名行。
        i = start
        while i < len(lines):
            if not commit_credit(lines[i].strip()):
                i += 1
                continue
            j = i
            while j < len(lines) and commit_credit(lines[j].strip()):
                j += 1
            k = j
            while k < len(lines) and not lines[k].strip():
                k += 1
            if k < len(lines) and lines[k].startswith("* "):
                lines[i:j] = ["\n"] * (j - i)
            i = j
    return "".join(lines)


def branch_text(ref):
    head, sep, rest = ref.partition("/")
    return rest if sep and fingerprint(head.casefold()) == AUTOMATION_BRANCH else ref


def event_text(event):
    # 评论只查本次提交的内容，避免反复报告关联讨论中的历史文本。
    for key in ("comment", "review", "pull_request", "issue", "release"):
        obj = event.get(key)
        if obj:
            for field in ("title", "name", "body"):
                value = obj.get(field)
                if value:
                    if field == "body" and key != "release":
                        value = without_credits(value)
                    yield field, value
            if key == "pull_request" and obj.get("head"):
                yield "分支", branch_text(obj["head"]["ref"])
            return
    for commit in event.get("commits", []):
        yield "提交", without_credits(commit["message"], commit=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group()
    source.add_argument("--stdin", action="store_true", help="只检查标准输入")
    source.add_argument("--event", type=Path, help="同时检查事件文件里的公开文本")
    source.add_argument("--fingerprint", action="store_true", help="按行从标准输入生成规则")
    parser.add_argument("--jobs", type=int, default=1, help="并行检查项目文件的进程数")
    args = parser.parse_args()
    if args.jobs < 1:
        parser.error("--jobs 必须为正整数")
    if args.fingerprint:
        for line in sys.stdin:
            word = "".join(c for c in normalize(line) if c.isalnum())
            if len(word) >= 2:
                print(len(word), fingerprint(word))
        return 0
    rules = read_rules(RULES)
    if args.stdin:
        return int(bool(check("输入", sys.stdin.read(), rules)))
    count = project(rules, args.jobs)
    if args.event:
        event = json.loads(args.event.read_text(encoding="utf-8"))
        for label, text in event_text(event):
            count += check(label, text, rules)
    if not count:
        print("已检查文本，未命中现有命名规则。")
    return int(bool(count))


if __name__ == "__main__":
    sys.exit(main())
