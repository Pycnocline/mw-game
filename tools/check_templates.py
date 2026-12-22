"""Parts template expansion and tilt checks shared by check_pack."""

LIMITS = {"core": 32, "arm": 8, "boxes": 32}  # after template expansion; arm is per direction


def value(v, params, errors, key):
    """Evaluate a template value: literal, {"param": p} or {"param": p, "add": n}."""
    if isinstance(v, dict):
        if set(v) - {"param", "add"} or v.get("param") not in params:
            errors.append(f"{key}: bad parameter reference {v}")
            return None
        base = params[v["param"]]
        if "add" in v:
            if isinstance(base, bool) or not isinstance(base, (int, float)):
                errors.append(f"{key}: parameter '{v['param']}' is not a number")
                return None
            return base + v["add"]
        return base
    return v


def lean(tilt, params, errors, key):
    """A box's tilt with the parameters in its pivot and shift filled in."""
    if not isinstance(tilt, dict):
        return tilt
    return {k: [value(a, params, errors, key) for a in v] if isinstance(v, list) else v for k, v in tilt.items()}


def expand(key, parts, templates, errors, fill=None):
    """Expand a template reference into plain box lists, or return parts as written."""
    if "template" not in parts:
        return parts
    tpl = (templates or {}).get(parts["template"])
    params = parts.get("params", {})
    if tpl is None:
        errors.append(f"{key}: unknown parts template '{parts['template']}'")
        return None
    need = set(tpl.get("params", [])) - set(tpl.get("reserved", []))
    if set(params) != need:
        errors.append(f"{key}: params must be exactly {sorted(need)}")
        return None
    if tpl.get("reserved") and fill is None:
        errors.append(f"{key}: template '{parts['template']}' has reserved params and is only valid as an overlay")
        return None
    params = {**params, **(fill or {})}
    out = {}
    for group in ("core", "arm", "boxes"):
        out[group] = [{"from": [value(a, params, errors, key) for a in b["from"]],
                       "to": [value(a, params, errors, key) for a in b["to"]],
                       "faces": {f: value(n, params, errors, key) for f, n in b["faces"].items()},
                       **{k: b[k] for k in ("glow", "flame") if k in b},
                       **({"tilt": lean(b["tilt"], params, errors, key)} if "tilt" in b else {})}
                      for b in tpl.get(group, [])]
        if not out[group]:
            del out[group]
    return out


def check_tilt(key, group, t, errors):
    """A box may lean about one horizontal axis: dir, deg 0-60, pivot and shift in 1/16 units."""
    ok = isinstance(t, dict) and set(t) <= {"dir", "deg", "pivot", "shift"} and t.get("dir") in (
        "north", "east", "south", "west") and isinstance(t.get("deg"), int) and 0 <= t["deg"] <= 60
    for name, lim, lo in (("pivot", 16, 0), ("shift", 16, -16)):
        v = t.get(name, [0, 0, 0]) if isinstance(t, dict) else None
        ok = ok and isinstance(v, list) and len(v) == 3 and all(
            isinstance(a, (int, float)) and not isinstance(a, bool) and lo <= a <= lim
            and a * 2 == int(a * 2) for a in v)
    if not ok:
        errors.append(f"{key}: parts.{group} tilt needs dir, deg 0-60, pivot 0..16, shift -16..16")
