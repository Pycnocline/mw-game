"""画钓鱼三件物品的图标（自绘，16×16）。由 pack_items 调用。"""
from PIL import Image

def rod():
    im = Image.new("RGBA", (16, 16))
    for i in range(12):
        x, y = 2 + i, 13 - i
        im.putpixel((x, y), (138, 98, 52, 255))
        im.putpixel((x, y + 1), (92, 64, 34, 255))
    for y in range(3, 12):
        im.putpixel((14, y), (214, 218, 222, 255))
    for xy, c in [((14, 12), (200, 70, 60)), ((14, 13), (236, 236, 236)), ((13, 13), (120, 126, 134))]:
        im.putpixel(xy, c + (255,))
    return im


def fish(body, belly, edge):
    im = Image.new("RGBA", (16, 16))
    for x in range(2, 12):
        half = [1, 2, 3, 3, 3, 3, 3, 2, 2, 1][x - 2]
        for y in range(8 - half, 8 + half):
            tone = edge if y in (8 - half, 8 + half - 1) else (belly if y >= 8 else body)
            im.putpixel((x, y), tone + (255,))
    for x, half in [(12, 1), (13, 2), (14, 3)]:
        for y in range(8 - half, 8 + half):
            im.putpixel((x, y), edge + (255,))
    im.putpixel((4, 7), (24, 28, 34, 255))
    return im


def fishing_icons():
    return {"fishing_rod": rod(), "raw_fish": fish((106, 140, 160), (188, 206, 214), (62, 86, 104)),
            "cooked_fish": fish((190, 120, 52), (226, 168, 92), (118, 68, 30))}
