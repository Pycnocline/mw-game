"""供检查工具共用的源码树遍历。显式报告链接，不跟随链接读取内容。"""

import os
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
WORKSPACES = (Path("."), Path("network"), Path("client"))


def entries(root):
    for folder, dirs, files in os.walk(root):
        base = Path(folder)
        excluded = {".git", "__pycache__"}
        if base.relative_to(root) in WORKSPACES:
            excluded.add("target")
        # 仅跳过工作区自己的构建目录，源码中同名子目录照常检查。
        dirs[:] = sorted(set(dirs) - excluded)
        for name in dirs:
            if (base / name).is_symlink():
                yield base / name
        for name in sorted(files):
            path = base / name
            if path.is_symlink() or path.is_file():
                yield path
