"""生成默认资源包的程序化可爱风格音效（42 类、128 个变体）。

零外部录音依赖，仅需 Python 标准库与 numpy；相同输入跨平台输出完全一致。
爆炸声例外：由 build_blast_sounds.py 从录音剪出，这里不删它的文件，只在 sounds.txt 里登记。
用法：python3 -B tools/build_sounds.py [资源包目录]
"""

import sys
from pathlib import Path

from sound_dsp import level, write_wav
from sound_events import build_event_sounds
from sound_surfaces import build_surface_sounds

HEADER = "# 音效名 = 文件（随机挑一个）。由 tools/build_sounds.py 程序合成，可整体替换。"
RECORDED = {
    key: [f"{key.replace('.', '_')}_{n}.wav" for n in (1, 2, 3)]
    for key in ("blast.near", "blast.far")
}


def all_sounds():
    """返回全部定完响度的音效字典：{音效键: [采样数组...]}。"""
    raw = {}
    raw.update(build_surface_sounds())
    raw.update(build_event_sounds())
    return {key: [level(clip, db) for clip in clips] for key, (clips, db) in raw.items()}


def write_pack(pack_dir):
    """把全部音效和 sounds.txt 写入指定资源包目录。"""
    pack = Path(pack_dir)
    sounds = all_sounds()
    out = pack / "sounds"
    out.mkdir(parents=True, exist_ok=True)
    kept = {name for names in RECORDED.values() for name in names}
    for old in out.glob("*.wav"):
        if old.name not in kept:
            old.unlink()
    table = [HEADER]
    for key, clips in sounds.items():
        names = [f"{key.replace('.', '_')}_{idx + 1}.wav" for idx in range(len(clips))]
        for name, clip in zip(names, clips):
            write_wav(out / name, clip)
        table.append(f"{key} = {', '.join(names)}")
    table += [f"{key} = {', '.join(names)}" for key, names in RECORDED.items()]
    (pack / "sounds.txt").write_text("\n".join(table) + "\n", encoding="utf-8")
    return sounds


def main(argv):
    pack = Path(argv[1] if len(argv) > 1 else "assets/packs/default")
    sounds = write_pack(pack)
    total = sum(len(clips) for clips in sounds.values())
    print(f"已生成 {len(sounds)} 类、{total} 个音效到 {pack / 'sounds'}")


if __name__ == "__main__":
    main(sys.argv)
