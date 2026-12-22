"""Static i18n check: block non-test CJK string literals and verify lang packs."""

from pathlib import Path
import json
import re
import sys

from i18n_rules import PLAYER_VISIBLE_FILES

ROOT = Path(__file__).resolve().parent.parent
MIGRATED_DIRS = (
    "crates/mw-ui/src",
    "client/chat/src",
)
LOG_LINE_RE = re.compile(r"^\s*(?:eprintln!|println!|diag::log\(|eprint!|print!)")
ITEMS_DIR = "crates/mw-sandbox/data/themes"
PACK_DIR = "assets/packs/default/lang"
KEY_RE = re.compile(r"^[a-z0-9_.:-]+$")
CJK_RE = re.compile(r"[\u4e00-\u9fff]")


def parse_lang_text(text: str, source: str) -> tuple[dict[str, str], list[str]]:
    """Parse `key = value` lang pack text and return entries plus errors."""
    entries: dict[str, str] = {}
    errors: list[str] = []
    for idx, line in enumerate(text.splitlines(), 1):
        trimmed = line.lstrip()
        if not trimmed or trimmed.startswith("#"):
            continue
        if "=" not in trimmed:
            errors.append(f"{source}:{idx}: expected 'key = value'")
            continue
        raw_key, raw_val = trimmed.split("=", 1)
        key = raw_key.strip()
        if not KEY_RE.match(key):
            errors.append(f"{source}:{idx}: invalid key '{key}'")
            continue
        if key in entries:
            errors.append(f"{source}:{idx}: duplicate key '{key}'")
            continue
        val = raw_val.strip()
        i = 0
        bad_escape = False
        while i < len(val):
            if val[i] == "\\":
                if i + 1 >= len(val):
                    errors.append(f"{source}:{idx}: trailing backslash")
                    bad_escape = True
                    break
                if val[i + 1] not in ("n", "r", "t", "\\"):
                    errors.append(f"{source}:{idx}: unknown escape '\\{val[i + 1]}'")
                    bad_escape = True
                    break
                i += 2
            else:
                i += 1
        if not bad_escape:
            entries[key] = val
    return entries, errors


def check_packs(root: Path = ROOT) -> list[str]:
    """Validate zh_cn.txt and en_us.txt syntax, duplicates, and key parity."""
    pack_root = root / PACK_DIR
    zh_path = pack_root / "zh_cn.txt"
    en_path = pack_root / "en_us.txt"
    errors: list[str] = []
    for path in (zh_path, en_path):
        if not path.is_file():
            errors.append(f"missing language pack: {path.relative_to(root)}")
    if errors:
        return errors
    zh, zh_err = parse_lang_text(zh_path.read_text(encoding="utf-8"), f"{PACK_DIR}/zh_cn.txt")
    en, en_err = parse_lang_text(en_path.read_text(encoding="utf-8"), f"{PACK_DIR}/en_us.txt")
    errors.extend(zh_err)
    errors.extend(en_err)
    for key in sorted(set(zh) - set(en)):
        errors.append(f"{PACK_DIR}/en_us.txt: missing key '{key}' present in zh_cn.txt")
    for key in sorted(set(en) - set(zh)):
        errors.append(f"{PACK_DIR}/zh_cn.txt: missing key '{key}' present in en_us.txt")
    return errors


def _is_test_path(path: Path) -> bool:
    if "tests" in path.parts:
        return True
    name = path.name
    return name == "tests.rs" or name.endswith("_tests.rs")


def scan_rust_cjk_literals(source: str, rel_path: str) -> list[str]:
    """Scan Rust source for non-test, non-log string literals containing CJK chars."""
    lines = source.splitlines()
    errors: list[str] = []
    i = 0
    n = len(source)
    line = 1
    brace_depth = 0
    pending_cfg_test = False
    test_block_depths: list[int] = []

    def in_test() -> bool:
        return bool(test_block_depths)

    def advance_newline(ch: str) -> None:
        nonlocal line
        if ch == "\n":
            line += 1

    while i < n:
        ch = source[i]
        nxt = source[i + 1] if i + 1 < n else ""

        # Line comment
        if ch == "/" and nxt == "/":
            i += 2
            while i < n and source[i] != "\n":
                i += 1
            continue

        # Block comment (nested)
        if ch == "/" and nxt == "*":
            depth = 1
            i += 2
            while i < n and depth > 0:
                if source[i] == "/" and i + 1 < n and source[i + 1] == "*":
                    depth += 1
                    i += 2
                elif source[i] == "*" and i + 1 < n and source[i + 1] == "/":
                    depth -= 1
                    i += 2
                else:
                    advance_newline(source[i])
                    i += 1
            continue

        # Attribute #[cfg(test)]
        if ch == "#" and nxt == "[":
            end = source.find("]", i + 2)
            if end != -1:
                attr = source[i : end + 1]
                compact = re.sub(r"\s+", "", attr)
                if "cfg(test)" in compact or compact == "#[test]":
                    pending_cfg_test = True
                for c in attr:
                    advance_newline(c)
                i = end + 1
                continue

        # Raw string literal: r#"..."# or br#"..."#
        raw_start = None
        if ch == "r" and (i == 0 or not (source[i - 1].isalnum() or source[i - 1] == "_")):
            raw_start = i + 1
        elif (
            ch == "b"
            and nxt == "r"
            and (i == 0 or not (source[i - 1].isalnum() or source[i - 1] == "_"))
        ):
            raw_start = i + 2
        if raw_start is not None:
            j = raw_start
            while j < n and source[j] == "#":
                j += 1
            hashes = j - raw_start
            if j < n and source[j] == '"':
                lit_line = line
                closing = '"' + "#" * hashes
                end = source.find(closing, j + 1)
                if end == -1:
                    break
                content = source[j + 1 : end]
                if not in_test() and CJK_RE.search(content):
                    snippet = content.replace("\n", "\\n")[:40]
                    errors.append(f"{rel_path}:{lit_line}: CJK literal \"{snippet}\"")
                for c in source[j : end + len(closing)]:
                    advance_newline(c)
                i = end + len(closing)
                continue

        # Regular string literal (or b"...")
        if ch == '"':
            lit_line = line
            i += 1
            buf: list[str] = []
            while i < n:
                sc = source[i]
                if sc == "\\":
                    if i + 1 < n:
                        buf.append(source[i : i + 2])
                        advance_newline(source[i + 1])
                        i += 2
                        continue
                    i += 1
                    break
                if sc == '"':
                    i += 1
                    break
                buf.append(sc)
                advance_newline(sc)
                i += 1
            content = "".join(buf)
            if not in_test() and CJK_RE.search(content) and not LOG_LINE_RE.match(lines[lit_line - 1]):
                snippet = content.replace("\n", "\\n")[:40]
                errors.append(f"{rel_path}:{lit_line}: CJK literal \"{snippet}\"")
            continue

        # Char literal vs lifetime
        if ch == "'":
            if i + 1 < n and source[i + 1] == "\\":
                end = source.find("'", i + 3)
                if end != -1 and end - i <= 12:
                    i = end + 1
                    continue
            elif i + 2 < n and source[i + 2] == "'":
                i += 3
                continue
            i += 1
            continue

        if ch == "{":
            brace_depth += 1
            if pending_cfg_test:
                test_block_depths.append(brace_depth)
                pending_cfg_test = False
            i += 1
            continue

        if ch == "}":
            if test_block_depths and brace_depth == test_block_depths[-1]:
                test_block_depths.pop()
            brace_depth = max(0, brace_depth - 1)
            i += 1
            continue

        if ch == ";" and pending_cfg_test:
            # e.g. `#[cfg(test)] mod tests;`
            pending_cfg_test = False

        advance_newline(ch)
        i += 1

    return errors


def check_items_coverage(root: Path = ROOT) -> list[str]:
    """Verify every item key in the sandbox theme files has an `item.<key>` entry in both packs."""
    items = [
        it
        for path in sorted((root / ITEMS_DIR).glob("*.json"))
        for it in json.loads(path.read_text(encoding="utf-8"))["items"]
    ]
    if not items:
        return [] if not (root / ITEMS_DIR).is_dir() else [f"{ITEMS_DIR}: no items found"]
    pack_root = root / PACK_DIR
    zh, _ = parse_lang_text((pack_root / "zh_cn.txt").read_text(encoding="utf-8"), "zh_cn.txt")
    en, _ = parse_lang_text((pack_root / "en_us.txt").read_text(encoding="utf-8"), "en_us.txt")
    errors: list[str] = []
    for it in items:
        key = f"item.{it['key']}"
        if key not in zh:
            errors.append(f"{PACK_DIR}/zh_cn.txt: missing item key '{key}'")
        if key not in en:
            errors.append(f"{PACK_DIR}/en_us.txt: missing item key '{key}'")
    return errors


def check_sources(
    root: Path = ROOT,
    dirs: tuple[str, ...] = MIGRATED_DIRS,
    files: tuple[str, ...] = PLAYER_VISIBLE_FILES,
) -> list[str]:
    """Scan migrated directories and player-visible files for non-test CJK literals."""
    errors: list[str] = []
    for rel_dir in dirs:
        base = root / rel_dir
        if not base.is_dir():
            errors.append(f"missing source directory: {rel_dir}")
            continue
        for path in sorted(base.rglob("*.rs")):
            rel = path.relative_to(root)
            if not _is_test_path(rel):
                errors.extend(scan_rust_cjk_literals(path.read_text(encoding="utf-8"), str(rel)))
    for rel_file in files:
        path = root / rel_file
        if path.is_file():
            errors.extend(scan_rust_cjk_literals(path.read_text(encoding="utf-8"), rel_file))
    return errors


def main() -> int:
    errors = check_packs(ROOT) + check_items_coverage(ROOT) + check_sources(ROOT)
    if errors:
        print("\n".join(errors), file=sys.stderr)
        return 1
    print(f"i18n check passed: {PACK_DIR}, {ITEMS_DIR}, {len(PLAYER_VISIBLE_FILES)} player-visible files, and {', '.join(MIGRATED_DIRS)}.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
