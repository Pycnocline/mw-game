"""手绘贴图：脚本画不出来，提交在默认包里的 PNG（含 `_m.png`）本身就是原稿。

生成器照抄这些文件，重新生成默认包不会把它们盖掉。要改画面就直接改 PNG；
要让某张贴图改回脚本绘制，把它从这里删掉。目前是 #1226 的 18 台机器（Pycnocline）。"""
from functools import lru_cache
from pathlib import Path

from PIL import Image

from pack_extra import tube_tiles
from pack_machines import machine_tiles
from pack_machines_heavy import heavy_machine_tiles

TILES = Path(__file__).resolve().parent.parent / "assets/packs/default/textures/block"
MACHINES = ("assembler", "battery", "cooler_t2", "cooling_rack", "crusher", "electrolyzer_t1", "former_t1",
            "fractionator_t2", "fractionator_t3", "generator", "lathe_t1", "press", "smelting_furnace_t1",
            "still_t1", "warehouse", "water_pump_t1", "wire_drawer_t1")
NAMES = frozenset({f"{m}_{face}" for m in MACHINES for face in ("front", "side", "top")}
                  | {"solar_panel_t1_side", "solar_panel_t1_top"})


def load(name):
    """第 `name` 张原稿。"""
    with Image.open(TILES / (name + ".png")) as img:
        return img.convert("RGBA")


def surface(name):
    """同一张原稿的材质图。"""
    return load(name + "_m")


@lru_cache(None)
def _scripted():
    return {**machine_tiles(16), **heavy_machine_tiles(16), **tube_tiles(16)}


def scripted(name):
    """脚本版的同名贴图：改画的材质包仍照它定材质。"""
    return _scripted()[name].convert("RGBA")
