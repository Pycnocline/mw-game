"""离线校验所有 mw-mod-* 玩法包清单：唯一标识、命名规则、独占域/命名空间、冲突、循环依赖与 Cargo 对齐。"""

from pathlib import Path
import re
import sys
import tomllib

from project_files import ROOT

IDENT_RE = re.compile(r"^[a-z][a-z0-9_]*$")
DOM_SEG_RE = re.compile(r"^[a-z][a-z0-9_-]*$")
STR_LIT_RE = re.compile(r'"([^"\\]*)"')
CONST_STR_RE = re.compile(r"\b(?:pub(?:\([^)]*\))?\s+)?const\s+([A-Z_][A-Z0-9_]*)\s*:\s*(?:&(?:'static\s+)?str)\s*=\s*\"([^\"\\]*)\"\s*;")
MANIFEST_HEAD_RE = re.compile(r"\bpub\s+const\s+MANIFEST\s*:\s*(?:mw_runtime::)?PackManifest\s*=\s*(?:mw_runtime::)?PackManifest\s*\{")
SEMVER_RE = re.compile(r"(?:mw_runtime::)?SemVer::new\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*\)")
DEP_RE = re.compile(r"(?:mw_runtime::)?PackDep\s*\{([^}]*)\}")
FIELD_RE = re.compile(r"\b(id|version|engine_min|deps|conflicts|namespaces|domains|min_version)\s*:")


def strip_comments(text):
    """移除 // 行注释（保留字符串字面量内的 //）。"""
    out = []
    for line in text.splitlines():
        in_str = False
        esc = False
        i = 0
        while i < len(line):
            ch = line[i]
            if esc:
                esc = False
            elif ch == "\\" and in_str:
                esc = True
            elif ch == '"':
                in_str = not in_str
            elif not in_str and line[i:i + 2] == "//":
                line = line[:i]
                break
            i += 1
        out.append(line)
    return "\n".join(out)


def extract_brace_body(text, open_idx):
    """从 '{' 位置提取匹配的 {...} 内部文本。"""
    depth = 0
    in_str = False
    esc = False
    for i in range(open_idx, len(text)):
        ch = text[i]
        if esc:
            esc = False
        elif ch == "\\" and in_str:
            esc = True
        elif ch == '"':
            in_str = not in_str
        elif not in_str:
            if ch == "{":
                depth += 1
            elif ch == "}":
                depth -= 1
                if depth == 0:
                    return text[open_idx + 1:i]
    raise ValueError("MANIFEST 声明缺少闭合大括号 '}'")


def split_fields(body):
    """按顶层逗号拆分结构体字段为 {field: expr}。"""
    parts, start, depth, bracket, paren, in_str, esc = [], 0, 0, 0, 0, False, False
    for i, ch in enumerate(body):
        if esc:
            esc = False
        elif ch == "\\" and in_str:
            esc = True
        elif ch == '"':
            in_str = not in_str
        elif not in_str:
            if ch == "{":
                depth += 1
            elif ch == "}":
                depth -= 1
            elif ch == "[":
                bracket += 1
            elif ch == "]":
                bracket -= 1
            elif ch == "(":
                paren += 1
            elif ch == ")":
                paren -= 1
            elif ch == "," and depth == 0 and bracket == 0 and paren == 0:
                parts.append(body[start:i])
                start = i + 1
    parts.append(body[start:])
    fields = {}
    for part in parts:
        part = part.strip()
        if not part:
            continue
        m = FIELD_RE.match(part)
        if not m:
            raise ValueError(f"无法识别的清单字段：{part}")
        fields[m.group(1)] = part[m.end():].strip()
    return fields


def resolve_str_atom(expr, consts):
    expr = expr.strip()
    m = STR_LIT_RE.fullmatch(expr)
    if m:
        return m.group(1)
    if expr in consts:
        return consts[expr]
    raise ValueError(f"无法离线解析字符串表达式：{expr}")


def parse_str_slice(expr, consts):
    expr = expr.strip()
    if not (expr.startswith("&[") and expr.endswith("]")):
        raise ValueError(f"期望字符串切片字面量，实际：{expr}")
    inner = expr[2:-1].strip()
    if not inner:
        return []
    return [resolve_str_atom(item, consts) for item in inner.split(",") if item.strip()]


def parse_semver(expr):
    m = SEMVER_RE.fullmatch(expr.strip())
    if not m:
        raise ValueError(f"无法离线解析 SemVer：{expr}")
    return tuple(int(g) for g in m.groups())


def parse_deps(expr, consts):
    expr = expr.strip()
    if not (expr.startswith("&[") and expr.endswith("]")):
        raise ValueError(f"期望依赖切片字面量，实际：{expr}")
    inner = expr[2:-1].strip()
    if not inner:
        return []
    deps = []
    for m in DEP_RE.finditer(inner):
        df = split_fields(m.group(1))
        if set(df.keys()) != {"id", "min_version"}:
            raise ValueError(f"PackDep 字段不完整：{m.group(1).strip()}")
        deps.append((resolve_str_atom(df["id"], consts), parse_semver(df["min_version"])))
    return deps


def valid_domain(s):
    if ":" in s:
        parts = s.split(":")
        return len(parts) == 2 and all(DOM_SEG_RE.fullmatch(p) for p in parts)
    return bool(DOM_SEG_RE.fullmatch(s))


def satisfies(version, minimum):
    return version[0] == minimum[0] and version[1:] >= minimum[1:]


def parse_crate_manifest(crate_dir, ws_version):
    cargo = tomllib.loads((crate_dir / "Cargo.toml").read_text(encoding="utf-8"))
    pkg = cargo["package"]
    crate_name = pkg["name"]
    raw_ver = pkg.get("version", "")
    crate_ver_str = ws_version if isinstance(raw_ver, dict) and raw_ver.get("workspace") else raw_ver
    crate_ver = tuple(int(x) for x in crate_ver_str.split("."))

    consts = {}
    found = []
    for rs in sorted((crate_dir / "src").rglob("*.rs")):
        clean = strip_comments(rs.read_text(encoding="utf-8"))
        for m in CONST_STR_RE.finditer(clean):
            consts[m.group(1)] = m.group(2)
        for m in MANIFEST_HEAD_RE.finditer(clean):
            found.append((rs, extract_brace_body(clean, m.end() - 1)))
    if len(found) != 1:
        raise ValueError(f"{crate_name} 应恰好声明一个 pub const MANIFEST，实际找到 {len(found)} 个")
    fields = split_fields(found[0][1])
    expected = {"id", "version", "engine_min", "deps", "conflicts", "namespaces", "domains"}
    if set(fields.keys()) != expected:
        raise ValueError(f"{crate_name} MANIFEST 字段集合不匹配：{sorted(fields.keys())}")
    return {
        "crate": crate_name,
        "crate_version": crate_ver,
        "id": resolve_str_atom(fields["id"], consts),
        "version": parse_semver(fields["version"]),
        "engine_min": parse_semver(fields["engine_min"]),
        "deps": parse_deps(fields["deps"], consts),
        "conflicts": parse_str_slice(fields["conflicts"], consts),
        "namespaces": parse_str_slice(fields["namespaces"], consts),
        "domains": parse_str_slice(fields["domains"], consts),
    }


def validate_manifests(manifests):
    errors = []
    by_id = {}
    for m in sorted(manifests, key=lambda x: x["crate"]):
        pid, crate = m["id"], m["crate"]
        if not IDENT_RE.fullmatch(pid):
            errors.append(f"{crate}: 非法包标识 {pid!r}")
            continue
        expected_id = crate.removeprefix("mw-mod-").replace("-", "_")
        if pid != expected_id:
            errors.append(f"{crate}: 包标识 {pid!r} 与 crate 名不对齐，期望 {expected_id!r}")
        if m["version"] != m["crate_version"]:
            errors.append(f"{crate}: 清单版本 {m['version']} 与 Cargo.toml 版本 {m['crate_version']} 不一致")
        if pid in by_id:
            errors.append(f"重复包标识 {pid!r}：{by_id[pid]['crate']} 与 {crate}")
            continue
        by_id[pid] = m

    ns_owner, dom_owner = {}, {}
    for pid in sorted(by_id):
        m = by_id[pid]
        for ns in m["namespaces"]:
            if not IDENT_RE.fullmatch(ns):
                errors.append(f"{pid}: 非法命名空间 {ns!r}")
            elif ns in ns_owner and ns_owner[ns] != pid:
                errors.append(f"命名空间冲突 {ns!r}：{ns_owner[ns]} 与 {pid}")
            else:
                ns_owner[ns] = pid
        for dom in m["domains"]:
            if not valid_domain(dom):
                errors.append(f"{pid}: 非法存档域 {dom!r}")
            elif dom in dom_owner and dom_owner[dom] != pid:
                errors.append(f"存档域冲突 {dom!r}：{dom_owner[dom]} 与 {pid}")
            else:
                dom_owner[dom] = pid
        for other in m["conflicts"]:
            if not IDENT_RE.fullmatch(other):
                errors.append(f"{pid}: 非法互斥包标识 {other!r}")
            elif other == pid:
                errors.append(f"{pid}: 存在自互斥")
            elif other in by_id:
                a, b = sorted((pid, other))
                errors.append(f"互斥冲突：{a} 与 {b}")
        for dep_id, min_ver in m["deps"]:
            if not IDENT_RE.fullmatch(dep_id):
                errors.append(f"{pid}: 非法依赖标识 {dep_id!r}")
            elif dep_id not in by_id:
                errors.append(f"{pid}: 缺少依赖 {dep_id!r}")
            elif not satisfies(by_id[dep_id]["version"], min_ver):
                errors.append(f"{pid}: 依赖 {dep_id!r} 版本 {by_id[dep_id]['version']} 不满足 {min_ver}")

    done = set()
    while len(done) < len(by_id):
        ready = sorted(
            pid for pid, m in by_id.items()
            if pid not in done and all(d in done for d, _ in m["deps"] if d in by_id)
        )
        if not ready:
            stuck = sorted(pid for pid in by_id if pid not in done)
            errors.append(f"依赖存在环：{', '.join(stuck)}")
            break
        done.add(ready[0])
    return errors


def check_root(root=ROOT):
    ws_toml = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
    ws_version = ws_toml.get("workspace", {}).get("package", {}).get("version", "0.0.0")
    crates = sorted(p for p in (root / "crates").glob("mw-mod-*") if p.is_dir())
    manifests, errors = [], []
    for crate_dir in crates:
        try:
            manifests.append(parse_crate_manifest(crate_dir, ws_version))
        except ValueError as exc:
            errors.append(str(exc))
    if not errors:
        errors.extend(validate_manifests(manifests))
    return len(manifests), errors


def main():
    count, errors = check_root(ROOT)
    if errors:
        print("\n".join(errors), file=sys.stderr)
        return 1
    print(f"已校验 {count} 个 mw-mod-* 玩法包清单，无冲突或循环依赖。")
    return 0


if __name__ == "__main__":
    sys.exit(main())
