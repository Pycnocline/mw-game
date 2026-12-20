"""离线检查客户端锁文件中的 DX12 接口类型，覆盖非目标平台的快检。"""

import tomllib
import unittest

from check_structure import locked_edges
from project_files import ROOT


class GraphicsLockTests(unittest.TestCase):
    def test_dx12_device_and_allocator_share_windows_types(self):
        with (ROOT / "client/Cargo.lock").open("rb") as lock:
            edges = locked_edges(tomllib.load(lock)["package"])

        def dependency(owner, name):
            matches = [dep for dep in edges[owner] if dep.split()[0] == name]
            self.assertEqual(len(matches), 1, f"{owner} 的 {name} 依赖不唯一")
            return matches[0]

        # 声音、输入可依赖其他版本。只比对实际传递同一 DX12 设备的两方。
        hal = dependency(dependency("mw-graphics", "wgpu"), "wgpu-hal")
        allocator = dependency(hal, "gpu-allocator")
        self.assertEqual(dependency(hal, "windows"), dependency(allocator, "windows"))
