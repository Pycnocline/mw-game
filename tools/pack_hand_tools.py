"""手持工具图标：斧、铲和剪刀。"""
from pack_palette import RAMPS, new_tile


def haft():
    img = new_tile()
    for i in range(2, 12):
        img.putpixel((i, 15 - i), RAMPS["wood"][3])
    return img


def axe(head):
    img, c = haft(), RAMPS[head]
    for y, xs in ((2, range(10, 12)), (3, range(9, 14)), (4, range(9, 14)), (5, range(11, 14)), (6, range(11, 13))):
        for x in xs:
            img.putpixel((x, y), c[4] if y < 3 else c[3] if y < 5 else c[1])
    return img


def shovel(head):
    img, c = haft(), RAMPS[head]
    for y, xs in ((1, range(12, 14)), (2, range(11, 15)), (3, range(10, 15)), (4, range(10, 14)), (5, range(11, 13))):
        for x in xs:
            img.putpixel((x, y), c[4] if y < 3 else c[3] if y < 4 else c[1])
    return img


def shears():
    img, c, k = new_tile(), RAMPS["iron"], RAMPS["bark"]
    for i in range(8):
        img.putpixel((5 + i, 9 - i), c[4])
        img.putpixel((6 + i, 9 - i), c[2])
        img.putpixel((3 + i, 3 + i), c[3])
    for x, y in ((3, 10), (4, 10), (5, 11), (4, 12), (3, 12), (2, 11), (11, 11), (12, 11), (13, 12), (12, 13), (11, 13), (10, 12)):
        img.putpixel((x, y), k[2])
    return img
