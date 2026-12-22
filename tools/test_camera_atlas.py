"""监控图集自身要完整。材质包改动后图集可以晚一步重新生成（网页上缺的方块画成灰格），
所以这里不要求它与材质包逐像素一致，免得改贴图的提交被它拦下。"""
import importlib.util
import json
import struct
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
WEB = Path(__file__).resolve().parents[1] / "web"


class CameraAtlasTest(unittest.TestCase):
    def test_index_points_inside_the_committed_image(self):
        data = json.loads((WEB / "camera-atlas.json").read_text(encoding="utf-8"))
        # PNG 头里的宽高，不需要图像库。
        size = struct.unpack(">II", (WEB / "camera-atlas.png").read_bytes()[16:24])
        self.assertEqual(size, (data["columns"] * data["tile"], data["rows"] * data["tile"]))
        slots = data["columns"] * data["rows"]
        self.assertTrue(all(0 <= t < slots for pair in data["blocks"].values() for t in pair))

    # 生成工具和其他材质包工具一样需要 Pillow，部分 CI 环境没有装。
    @unittest.skipUnless(importlib.util.find_spec("PIL"), "Pillow is not installed")
    def test_the_tool_still_reads_the_default_pack(self):
        import build_camera_atlas as atlas

        image, data = atlas.build()
        self.assertGreater(len(data["blocks"]), 100)
        self.assertEqual(image.width, data["columns"] * data["tile"])


if __name__ == "__main__":
    unittest.main()
