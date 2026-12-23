"""生成八景同帧对照、木纹与旧色统计，可选生成无损慢放短片。"""

import argparse
from functools import lru_cache
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

if __package__:
    from .detail import FRAMES, H, PATHS, W, Panels, audit
else:
    from detail import FRAMES, H, PATHS, W, Panels, audit


BG, FG, DIM, ACCENT = "#11171e", "#eff4fa", "#b5c1ce", "#7bdfcb"
COLORS = (DIM, "#ffc38a", ACCENT, DIM, DIM)
LABELS = ("高采样参考", "甲   通用 + 修正", "乙   独立时域", "自研", "通用")
STILLS = (
    ("lamp-room", "暗室木墙", 0, 58),
    ("golden-village", "村屋窗沿", 0, 66),
    ("lantern-pond", "水边灯座", 93, 113),
)
WALKS = (
    ("lamp-room", "暗室桌沿", 134, 154),
    ("golden-village", "村屋窗沿", 4, 80),
    ("rain-valley", "雨中草叶", 107, 142),
)
ZOOMS = (
    ("lamp-room", "暗室 · 木墙和桌沿", 170, 130),
    ("golden-village", "村落 · 窗框和植被", 36, 78),
    ("rain-valley", "雨谷 · 雨丝和草叶", 145, 128),
)
SIZE = (1440, 664)
FPS = 60
REPEATS = (1, 6)


def captions(font_path):
    """按字号复用调用方提供的本地字体，不下载或打包字库。"""
    from PIL import ImageDraw, ImageFont

    @lru_cache(maxsize=8)
    def font(size):
        return ImageFont.truetype(str(font_path), size)

    def label(canvas, x, y, text, size=17, color=FG):
        draw = ImageDraw.Draw(canvas)
        draw.text((x, y), text, anchor="lm", fill=color, font=font(size))

    font(17)
    return label


def expand(panel, x, y, w, h):
    """裁剪后整倍复制像素，保持方块边缘。"""
    from PIL import Image

    if not (0 <= x < x + w <= W and 0 <= y < y + h <= H):
        raise ValueError("放大区域超出画面")
    crop = panel[y:y+h, x:x+w]
    return Image.fromarray(crop.repeat(2, axis=0).repeat(2, axis=1))


def board(source, label, path):
    """同帧截取，每列坐标与帧号一致。"""
    from PIL import Image

    static = path == "still"
    scene_list, frame = (STILLS, 31) if static else (WALKS, 15)
    title = "静止机位" if static else "走动机位"
    canvas = Image.new("RGB", (1416, 816), BG)
    label(canvas, 20, 31, f"两倍重建   /   {title}", 25)
    label(canvas, 895, 31, f"帧号 {frame:02d}   ·   原图 {W} × {H}   ·   局部像素放大 2 倍", 18, DIM)
    for i, text in enumerate(LABELS):
        label(canvas, 20 + i * 278, 77, text, 19, COLORS[i])
    for j, (scene, name, x, y) in enumerate(scene_list):
        panels = source.read(scene, path, frame)
        top = 125 + j * 231
        label(canvas, 20, top - 17, f"{name}     ({x}, {y})     132 × 92", 15, DIM)
        for i, panel in enumerate(panels):
            canvas.paste(expand(panel, x, y, 132, 92), (20 + i * 278, top))
    return canvas


def screen(source, label, scene, title, x, y, frame, slow):
    """保留五路完整原始像素，右下三幅按相同坐标整倍放大。"""
    from PIL import Image

    panels = source.read(scene, "walk", frame)
    canvas = Image.new("RGB", SIZE, BG)
    label(canvas, 12, 25, f"走动机位    /    {title}", 23)
    pace = f"1/{slow} 倍慢放" if slow > 1 else "原速"
    label(canvas, 945, 25, f"{pace}     ·     {FPS} 帧/秒     ·     帧号 {frame:02d} / 31", 18, ACCENT)
    for i, panel in enumerate(panels):
        left, top = 12 + (i % 3) * 476, 79 + (i // 3) * 294
        label(canvas, left, top - 18, LABELS[i], 18, COLORS[i])
        canvas.paste(Image.fromarray(panel), (left, top))
    label(canvas, 964, 355, "局部放大 2 倍         参考    /    甲    /    乙", 17, DIM)
    for i, panel in enumerate(panels[:3]):
        canvas.paste(expand(panel, x, y, 72, 120), (964 + i * 160, 381))
    label(canvas, 12, 645, f"原图 {W} × {H}     ·     放大窗口左上角 ({x}, {y})     ·     72 × 120", 15, DIM)
    return canvas.tobytes()


def frames(source, label):
    """每处景观先按采样速度播放，再重复原帧慢放，不插值。"""
    for args in ZOOMS:
        for repeat in REPEATS:
            for frame in range(FRAMES):
                raw = screen(source, label, *args, frame, repeat)
                for _ in range(repeat):
                    yield raw


def movie(source, label, out):
    """编码完整 RGB 视频，再回读解码结果核对帧数和逐像素字节摘要。"""
    dest = out / "comparison.mp4"
    cmd = [
        "ffmpeg", "-v", "error", "-nostdin", "-n", "-f", "rawvideo", "-pix_fmt", "rgb24",
        "-s", f"{SIZE[0]}x{SIZE[1]}", "-framerate", str(FPS), "-i", "pipe:0", "-an",
        "-c:v", "libx264rgb", "-pix_fmt", "rgb24", "-threads", "2", "-preset", "veryfast",
        "-qp", "0", "-movflags", "+faststart", str(dest),
    ]
    digest = hashlib.sha256()
    count = 0
    with subprocess.Popen(cmd, stdin=subprocess.PIPE) as encoder:
        with encoder.stdin as pipe:
            for raw in frames(source, label):
                pipe.write(raw)
                digest.update(raw)
                count += 1
        if encoder.wait() != 0:
            raise RuntimeError("视频编码失败")
    check = subprocess.check_output([
        "ffmpeg", "-v", "error", "-nostdin", "-threads", "2", "-i", str(dest), "-an",
        "-fps_mode", "passthrough", "-pix_fmt", "rgb24", "-f", "hash", "-hash", "sha256", "-",
    ]).decode().strip().split("=")[-1]
    if check.lower() != digest.hexdigest() or count != len(ZOOMS) * FRAMES * sum(REPEATS):
        raise RuntimeError("视频回读与原始图像不符")
    return dict(
        rgb24_sha256=check, frames=count, fps=FPS, clip_zooms=ZOOMS,
        repeats=REPEATS, size=SIZE,
    )


def generate(root, out, font, video):
    """完整复核后才写出结果目录，不覆盖已有输出。"""
    if out.exists():
        raise FileExistsError(f"已有输出目录 {out}")
    if not font.is_file():
        raise ValueError("需要本地中文字体文件")
    if video and not shutil.which("ffmpeg"):
        raise RuntimeError("未找到 ffmpeg，可用 --no-video 跳过短片")
    label = captions(font)
    source = Panels(root)
    report = audit(source)
    out.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=out.parent) as temp:
        work = Path(temp)
        for path in PATHS:
            board(source, label, path).save(work / f"{path}.png")
        if video:
            report["video"] = movie(source, label, work)
        text = json.dumps(report, indent=2, allow_nan=False)
        (work / "detail.json").write_text(text, encoding="utf-8")
        out.mkdir()
        for file in work.iterdir():
            file.rename(out / file.name)
    return report


def main():
    """从命令行读取两条路线评分时导出的五列图。"""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("panels", type=Path, help="八景同帧图目录")
    parser.add_argument("out", type=Path, help="新建结果目录")
    parser.add_argument("--no-video", action="store_true", help="只生成图片和统计")
    parser.add_argument("--font", type=Path, required=True, help="本地中文字体文件")
    args = parser.parse_args()
    try:
        generate(args.panels, args.out, args.font, not args.no_video)
    except ModuleNotFoundError as error:
        if error.name != "PIL":
            raise
        parser.error("需要在开发环境安装 Pillow")
    except (OSError, RuntimeError, ValueError, subprocess.CalledProcessError) as error:
        parser.error(str(error))
    print(args.out / "detail.json")


if __name__ == "__main__":
    main()
