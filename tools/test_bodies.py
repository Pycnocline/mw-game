"""The machines' cells the game reads must be the ones their shapes give."""
import unittest

import gen_bodies as bodies


class BodyTest(unittest.TestCase):
    def test_the_data_files_are_what_the_shapes_give(self):
        self.assertEqual(bodies.written(), bodies.texts(), "run tools/gen_bodies.py")

    def test_every_cell_can_be_traced_home(self):
        for module in bodies.placed().values():
            for name in module.BLOCKS.values():
                size, cells = bodies.body(module, name)
                home = (size[0] // 2, 0, 0)
                self.assertEqual(bodies.reached(cells, home), cells, name)


if __name__ == "__main__":
    unittest.main()
