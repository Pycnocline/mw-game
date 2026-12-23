"""用可手算的图案复核纹理、旧色指标与媒体隔离。"""

import importlib.util
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import numpy as np

if __package__:
    from . import detail, visual
else:
    import detail
    import visual


def row(values):
    """每个数字生成一个等亮度的 RGB 像素。"""
    return np.repeat(np.array(values, dtype=np.uint8)[None, :, None], 3, axis=2)


class DetailTests(unittest.TestCase):
    def test_edge_direction_cap_and_magnitude(self):
        # 甲与参考完全相同。乙反向，自研过锐，通用只保留一半梯度。
        ref = row([0, 80, 0])
        panels = np.stack((ref, ref, 80 - ref, ref * 2, ref // 2))
        wood = detail.Wood()
        with patch.object(detail, "ROIS", ((0, 0, 3, 1),)):
            wood.add(panels)
        summary = wood.report()
        self.assertEqual(summary["all_edges"], 2)
        self.assertEqual(summary["strong_edges"], 2)
        scores = summary["methods"]
        for key, expected in zip(detail.METHODS, (1, 0, 1, 0.5)):
            self.assertAlmostEqual(scores[key]["retention"], expected)
        self.assertEqual(scores["A"]["gradient_mae"], 0)
        self.assertAlmostEqual(scores["own"]["gradient_mae"], 80 / 255)

    def test_flat_reference(self):
        wood = detail.Wood()
        wood.add(np.zeros((5, detail.H, detail.W, 3), dtype=np.uint8))
        with self.assertRaises(ValueError):
            wood.report()

    def test_projection_change_mask_and_weighting(self):
        # 最后一列只变化 7/255，应完全排除。前两列变化能量为 1:4。
        now, previous = row([100, 200, 7]), row([200, 0, 0])
        sample = np.stack((now, now, previous, row([255, 240, 254]), row([150, 100, 7])))
        stats = detail.Motion()
        stats.add(sample, previous)
        summary = stats.report()
        self.assertEqual(summary["changed_pixels"], 2)
        scores = summary["methods"]
        for key, expected in zip(detail.METHODS, (0, 1, 0.2, 0.5)):
            self.assertAlmostEqual(scores[key]["old_fraction"], expected)
        self.assertAlmostEqual(scores["B"]["changed_mae"], 150 / 255)

    def test_reset_between_sequences(self):
        class Source:
            def read(self, scene, path, frame):
                x = row([10, 60]) if scene == "lamp-room" else row([120, 200])
                return np.stack([x] * 5)

        with patch.object(detail, "ROIS", ((0, 0, 2, 1),)):
            report = detail.audit(Source())
        self.assertEqual(report["frames_total"], 512)
        for path in detail.PATHS:
            stats = report["motion"][path]["all"]
            self.assertEqual(stats["changed_pixels"], 0)
            self.assertIsNone(stats["methods"]["A"]["old_fraction"])
            self.assertIsNone(stats["methods"]["B"]["changed_mae"])

    def test_repeat_native_frames(self):
        def render(source, label, scene, title, x, y, frame, slow):
            return scene, frame, slow

        with patch.object(visual, "screen", render):
            frames = list(visual.frames(None, None))
        self.assertEqual(len(frames), 672)
        self.assertEqual(frames[31], ("lamp-room", 31, 1))
        self.assertEqual(frames[32:38], [("lamp-room", 0, 6)] * 6)
        self.assertEqual(frames[224], ("golden-village", 0, 1))

    def test_no_video_and_no_overwrite(self):
        with TemporaryDirectory() as temp:
            root = Path(temp)
            out = root / "review"
            with (
                patch.object(visual.shutil, "which", side_effect=AssertionError),
                patch.object(visual, "captions"),
                patch.object(visual, "audit", return_value={"test": 1}),
                patch.object(visual, "board") as board,
                patch.object(visual, "movie", side_effect=AssertionError),
            ):
                visual.generate(root, out, Path(__file__), False)
                self.assertEqual(board.call_count, 2)
                with self.assertRaises(FileExistsError):
                    visual.generate(root, out, Path(__file__), False)
            self.assertEqual(json.loads((out / "detail.json").read_text()), {"test": 1})


@unittest.skipUnless(importlib.util.find_spec("PIL"), "未安装可选图像库")
class PanelTests(unittest.TestCase):
    def test_split_and_change_detection(self):
        from PIL import Image

        with TemporaryDirectory() as temp:
            root = Path(temp)
            source = detail.Panels(root)
            path = root / "lamp-room-1-still-0000.png"
            columns = [np.full((256, 464, 3), i, "u1") for i in range(5)]
            Image.fromarray(np.hstack(columns)).save(path)
            panels = source.read("lamp-room", "still", 0)
            np.testing.assert_array_equal(panels, np.stack(columns))
            Image.fromarray(np.hstack(columns[::-1])).save(path)
            with self.assertRaises(ValueError):
                source.read("lamp-room", "still", 0)

    def test_reject_wrong_format(self):
        from PIL import Image

        with TemporaryDirectory() as temp:
            root = Path(temp)
            path = root / "lamp-room-1-still-0000.png"
            for mode, width in [("RGBA", 2320), ("RGB", 1856)]:
                Image.new(mode, (width, 256)).save(path)
                with self.assertRaises(ValueError):
                    detail.Panels(root).read("lamp-room", "still", 0)

    def test_full_panels_preserved(self):
        panels = np.random.default_rng(2687).integers(0, 256, (5, 256, 464, 3), dtype="u1")
        source = detail.Panels(".")
        with patch.object(source, "read", return_value=panels):
            raw = visual.screen(source, lambda *args: None, *visual.ZOOMS[0], 31, 1)
        canvas = np.frombuffer(raw, "u1").reshape(664, 1440, 3)
        for i, raw_panel in enumerate(panels):
            x, y = 12 + i % 3 * 476, 79 + i // 3 * 294
            np.testing.assert_array_equal(canvas[y:y+256, x:x+464], raw_panel)
        _, _, x, y = visual.ZOOMS[0]
        crop = panels[0, y:y+120, x:x+72]
        np.testing.assert_array_equal(canvas[381:621:2, 964:1108:2], crop)


if __name__ == "__main__":
    unittest.main()
