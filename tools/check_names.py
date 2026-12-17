"""检查项目文本和提交材料。规则只保存规范化长度与摘要。"""

import argparse
import hashlib
import html
import json
import os
from pathlib import Path
import re
import sys
import unicodedata
from urllib.parse import unquote

ROOT = Path(__file__).resolve().parents[1]
RULES = ROOT / "tools/name-rules.sha256"
WORKSPACES = (Path("."), Path("network"))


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


def check(label, text, rules):
    count = 0
    for number, line in enumerate(text.splitlines(), 1):
        if matches(line, rules):
            print(f"{label} 第 {number} 行需复核独立命名", file=sys.stderr)
            count += 1
    return count


def project_files():
    for folder, dirs, files in os.walk(ROOT):
        relative = Path(folder).relative_to(ROOT)
        excluded = {".git", "__pycache__"}
        if relative in WORKSPACES:
            excluded.add("target")
        # 在递归前剪枝，其他路径下的同名目录仍按源码检查。
        dirs[:] = sorted(set(dirs) - excluded)
        for filename in sorted(files):
            path = Path(folder) / filename
            if not path.is_symlink() and path.is_file():
                yield path


def project(rules):
    count = 0
    for path in project_files():
        name = path.relative_to(ROOT)
        # 只豁免自动化目录的首段、根目录的固定工具入口名。正文仍检查。
        label = name.as_posix()
        automation = fingerprint(name.parts[0]) == "bdcc6a2a85f645f62724fe8dafbf0581cb0c1d65f6a76cb2985a9172e31a473c"
        if automation:
            label = name.relative_to(name.parts[0]).as_posix()
        if fingerprint(label) == "6ebdb617a8104a7756d0cf36578ab01103dc9f07e4dc6feb751296b9c402faf7":
            label = "工具入口"
        if matches(label, rules):
            print("文件路径需复核独立命名，路径摘要 " + fingerprint(label)[:12], file=sys.stderr)
            count += 1
            label = "上述文件"
        if path == RULES or (name.parent in WORKSPACES and name.name == "Cargo.lock"):
            continue
        try:
            text = path.read_text(encoding="utf-8")
        except UnicodeDecodeError:
            continue
        if automation and label == "workflows/naming.yml":
            text = re.sub(r"\$[A-Z]+_EVENT_PATH\b", "", text)
        count += check(label, text, rules)
    return count


def event_text(event):
    # 评论只查本次提交的内容，避免反复报告关联讨论中的历史文本。
    for key in ("comment", "review", "pull_request", "issue", "release"):
        obj = event.get(key)
        if obj:
            for field in ("title", "name", "body"):
                if obj.get(field):
                    yield field, obj[field]
            if key == "pull_request" and obj.get("head"):
                yield "分支", obj["head"]["ref"]
            return
    for commit in event.get("commits", []):
        yield "提交", commit["message"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group()
    source.add_argument("--stdin", action="store_true", help="只检查标准输入")
    source.add_argument("--event", type=Path, help="同时检查事件文件里的公开文本")
    source.add_argument("--fingerprint", action="store_true", help="按行从标准输入生成规则")
    args = parser.parse_args()
    if args.fingerprint:
        for line in sys.stdin:
            word = "".join(c for c in normalize(line) if c.isalnum())
            if len(word) >= 2:
                print(len(word), fingerprint(word))
        return 0
    rules = read_rules(RULES)
    if args.stdin:
        return int(bool(check("输入", sys.stdin.read(), rules)))
    count = project(rules)
    if args.event:
        event = json.loads(args.event.read_text(encoding="utf-8"))
        for label, text in event_text(event):
            count += check(label, text, rules)
    if not count:
        print("已检查文本，未命中现有命名规则。")
    return int(bool(count))


if __name__ == "__main__":
    sys.exit(main())
