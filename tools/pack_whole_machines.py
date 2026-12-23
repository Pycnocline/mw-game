"""Keys of the big machines that are set down whole, read from the tables in `mw_content::whole_machines`."""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent / "crates"
SOURCE = ROOT / "mw-content/src"


def whole_machines():
    """Block keys without `base:`, in registration order. A topic is a `<topic>_items.rs` file listed in `TOPICS`."""
    listed = (SOURCE / "whole_machines.rs").read_text(encoding="utf-8")
    line = (ROOT / "mw-machine/src/press_line.rs").read_text(encoding="utf-8")
    parts = re.findall(r'"(\w+)"', re.search(r"PART_KEYS[^=]*= \[(.*?)\];", line, re.S).group(1))
    keys = []
    for topic in re.findall(r"crate::(\w+_items)::TOPIC", listed):
        text = (SOURCE / f"{topic}.rs").read_text(encoding="utf-8")
        table = re.search(r": \[Entry; (\d+)\] = \[(.*?)\n\];", text, re.S)
        found = [parts[int(n)] if n else key for key, n in re.findall(r'\(\s*(?:"(\w+)"|PART_KEYS\[(\d+)\]),\s*"', table.group(2))]
        if len(found) != int(table.group(1)):
            raise ValueError(f"{topic}.rs: read {len(found)} of {table.group(1)} machines")
        keys += found
    return keys
