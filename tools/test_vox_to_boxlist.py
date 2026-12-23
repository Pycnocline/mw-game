"""`tools/vox_to_boxlist.py` 的测试：自己拼一个最小的模型文件。"""
import struct
import unittest

from vox_to_boxlist import convert, read_keys


def chunk(name, body, children=b""):
    return struct.pack("<4sii", name, len(body), len(children)) + body + children


def model(voxels, colors):
    xyzi = struct.pack("<i", len(voxels)) + b"".join(bytes(v) for v in voxels)
    rgba = b"".join(bytes((*c, 255)) for c in colors).ljust(1024, b"\0")
    inner = chunk(b"SIZE", struct.pack("<iii", 4, 4, 4)) + chunk(b"XYZI", xyzi) + chunk(b"RGBA", rgba)
    return b"VOX " + struct.pack("<i", 150) + chunk(b"MAIN", b"", inner)


class VoxTest(unittest.TestCase):
    def test_up_axis_and_middle(self):
        # 一根 x 方向三格的梁，上面右端一格，后面再一格。
        voxels = [(0, 0, 0, 1), (1, 0, 0, 1), (2, 0, 0, 1), (2, 0, 1, 2), (0, 1, 0, 1)]
        keys = read_keys("# 说明\n#ff0000 base:stone\n#00FF00 base:glass\n")
        got = convert(model(voxels, [(255, 0, 0), (0, 255, 0)]), keys)
        cells = {}
        key = None
        for line in got.splitlines():
            if line.startswith("= "):
                key = line[2:]
                continue
            x0, y0, z0, x1, y1, z1, *mirror = line.split()
            self.assertEqual(mirror, [])
            for x in range(int(x0), int(x1) + 1):
                for y in range(int(y0), int(y1) + 1):
                    for z in range(int(z0), int(z1) + 1):
                        cells[x, y, z] = key
        stone = dict.fromkeys([(-1, 0, 1), (0, 0, 1), (1, 0, 1), (-1, 0, 0)], "base:stone")
        self.assertEqual(cells, {**stone, (1, 1, 1): "base:glass"})

    def test_missing_color_and_bad_input(self):
        data = model([(0, 0, 0, 1)], [(1, 2, 3)])
        with self.assertRaisesRegex(ValueError, "#010203"):
            convert(data, {})
        with self.assertRaises(ValueError):
            convert(b"nope", {})
        with self.assertRaises(ValueError):
            read_keys("stone")


if __name__ == "__main__":
    unittest.main()
