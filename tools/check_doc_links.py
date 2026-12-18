"""离线核对文档内链接：Markdown 相对链接指向的文件必须存在，
代码、脚本、工作流里写出的 docs/…/*.md 路径也必须存在。

用法：python3 -B tools/check_doc_links.py
退出码 0 表示全部有效；否则逐条列出“文件:行号 → 失效目标”。
"""

from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parent.parent
LINK = re.compile(r"\]\(\s*<?([^)\s>]+)>?(?:\s+\"[^\"]*\")?\s*\)")
REF_DEF = re.compile(r"^\s{0,3}\[[^\]]+\]:\s*<?(\S+?)>?(?:\s|$)")
DOC_PATH = re.compile(r"(?<![\w./-])(docs/[\w./-]+\.md)\b")
FENCE = re.compile(r"^\s*(```|~~~)")
SKIP_SCHEMES = ("http://", "https://", "mailto:", "data:", "tel:")
TEXT_SUFFIXES = {".rs", ".py", ".yml", ".yaml", ".toml", ".sh", ".json", ".html", ".js"}


def tracked():
    out = subprocess.run(
        ["git", "ls-files", "-z"], cwd=ROOT, check=True, capture_output=True
    ).stdout
    return [Path(p) for p in out.decode().split("\0") if p]


def markdown_targets(text):
    """产出 (行号, 目标)，跳过围栏代码块。"""
    fenced = False
    for no, line in enumerate(text.splitlines(), 1):
        if FENCE.match(line):
            fenced = not fenced
            continue
        if fenced:
            continue
        for m in LINK.finditer(line):
            yield no, m.group(1)
        m = REF_DEF.match(line)
        if m:
            yield no, m.group(1)


def check_markdown(rel, errors):
    text = (ROOT / rel).read_text(encoding="utf-8", errors="replace")
    for no, target in markdown_targets(text):
        if target.startswith(SKIP_SCHEMES) or target.startswith("#"):
            continue
        path = re.split(r"[#?]", target, maxsplit=1)[0]
        if not path:
            continue
        dest = (ROOT / path.lstrip("/")) if path.startswith("/") else (ROOT / rel).parent / path
        if not dest.resolve().exists():
            errors.append(f"{rel}:{no} → {target}")


def check_plain_paths(rel, errors):
    try:
        text = (ROOT / rel).read_text(encoding="utf-8")
    except (UnicodeDecodeError, OSError):
        return
    for no, line in enumerate(text.splitlines(), 1):
        for m in DOC_PATH.finditer(line):
            if "<" in m.group(1) or "*" in m.group(1):
                continue
            if not (ROOT / m.group(1)).exists():
                errors.append(f"{rel}:{no} → {m.group(1)}")


def main():
    errors = []
    for rel in tracked():
        if not (ROOT / rel).is_file():
            continue
        if rel.suffix == ".md":
            check_markdown(rel, errors)
            check_plain_paths(rel, errors)
        elif rel.suffix in TEXT_SUFFIXES and rel != Path("tools/check_doc_links.py"):
            check_plain_paths(rel, errors)
    if errors:
        print(f"发现 {len(errors)} 处失效的文档链接：")
        print("\n".join(errors))
        return 1
    print("文档链接全部有效")
    return 0


if __name__ == "__main__":
    sys.exit(main())
