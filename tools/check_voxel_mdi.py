"""同一设备、同一体素场景，对照多绘和逐条绘制，另可核对升级前的 PNG。"""

import argparse
import hashlib
import os
from pathlib import Path
import subprocess


def capture(exe, backend, tier, output, direct):
    env = os.environ.copy()
    env.pop("MW_PACK", None)
    env.pop("MW_NO_MDI", None)
    if direct:
        env["MW_NO_MDI"] = "1"
    args = [str(exe), str(output), "0.42", tier]
    if backend == "dx12":
        args.append("--compat")
    run = subprocess.run(args, env=env, stdout=subprocess.PIPE, encoding="utf-8", check=True)
    line = next((s for s in run.stdout.splitlines() if s.startswith("backend=")), "")
    fields = dict(kv.split("=", 1) for kv in line.split())
    if fields.get("backend") != backend or fields.get("mdi") != str(not direct).lower():
        raise SystemExit(f"{output} 后端或多绘开关不符，实际 {line!r}")
    if (tier == "high") != (int(fields["shadows"]) > 0):
        raise SystemExit(f"{output} 阴影通道与指定画质不符")
    print(output, line)
    return {key: int(fields[key]) for key in ("chunks", "pages", "draws")}


def compare(exe, backend, tier, output, before):
    name = f"{backend}-{tier}"
    mdi = output / f"{name}.png"
    direct = output / f"{name}-direct.png"
    a = capture(exe, backend, tier, mdi, direct=False)
    b = capture(exe, backend, tier, direct, direct=True)
    if a["chunks"] != 18 or (a["chunks"], a["pages"]) != (b["chunks"], b["pages"]):
        raise SystemExit("区块数或页数不符")
    # 固定小场景每个池各用一页，不透明和半透明各提交一次。
    if not (a["draws"] == a["pages"] == 2 < b["draws"] == 18):
        raise SystemExit("未按页合批")
    data = mdi.read_bytes()
    if data != direct.read_bytes():
        raise SystemExit(f"{name} 多绘与逐条绘制结果不一致")
    if before and data != (before / mdi.name).read_bytes():
        raise SystemExit(f"{name} 与升级前截图不一致")
    print(f"{name} PNG SHA256 {hashlib.sha256(data).hexdigest()}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path, help="voxel_shot 可执行文件")
    parser.add_argument("backend", choices=("vulkan", "dx12", "metal"))
    parser.add_argument("output", type=Path, help="保存本次截图的目录")
    parser.add_argument("--before", type=Path, help="升级前同设备截图目录")
    args = parser.parse_args()
    if args.before and args.before.resolve() == args.output.resolve():
        parser.error("请分开保存基线和本次截图")
    args.output.mkdir(parents=True, exist_ok=True)
    for tier in ("base", "high"):
        compare(args.exe.resolve(), args.backend, tier, args.output, args.before)


if __name__ == "__main__":
    main()
