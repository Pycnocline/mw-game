"""The full-size machines' cells the game reads must be the ones its shapes give."""
import unittest

import gen_big_hulls as hulls


class HullTest(unittest.TestCase):
    def test_the_data_file_is_what_the_shapes_give(self):
        self.assertEqual(hulls.OUT.read_text(encoding="utf-8"), hulls.text(), "run tools/gen_big_hulls.py")

    def test_every_cell_can_be_traced_home(self):
        for name in hulls.PIECES:
            rig = hulls.RIGS[name]()
            home = (rig["size"][0] // 2, 0, 0)
            cells = hulls.cells(rig)
            self.assertEqual(hulls.reached(cells, home), cells, name)


if __name__ == "__main__":
    unittest.main()
