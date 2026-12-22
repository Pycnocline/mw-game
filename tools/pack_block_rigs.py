"""Which blocks of the default pack stand in the world as a machine rig.

What a topic file may say is in `pack_rig_topics`."""
from gen_rigs import dump
from pack_rig_tiles import tiles
from pack_rig_topics import topics, write_topics


def merged(field):
    """One table out of the topics' own; a key that two topics claim is an error."""
    out = {}
    for topic, module in topics().items():
        for key, value in getattr(module, field, {}).items():
            if key in out:
                raise ValueError(f"{topic}: {field} already has {key}")
            out[key] = value
    return out


BLOCK_RIGS = merged("BLOCKS")


def _shapes():
    """The shipped rigs, topic by topic."""
    out = {}
    for topic, module in topics().items():
        names = {*getattr(module, "BLOCKS", {}).values(), *getattr(module, "LOOSE", ())}
        if names:
            out[topic] = {name: module.RIGS[name]() for name in sorted(names)}
    return out


def rig_block_tiles():
    """The tiles the shipped rigs use."""
    used = {t for shapes in _shapes().values() for rig in shapes.values() for g in rig["groups"] for s in g["solids"] for t in s["tex"].values()}
    return {name: image for name, image in tiles().items() if name in used}


def with_rigs(table):
    """The block table with the rig of each machine that has one."""
    return {name: {**entry, "rig": BLOCK_RIGS[name.removeprefix("base:")]} if name.removeprefix("base:") in BLOCK_RIGS else entry
            for name, entry in table.items()}


def write_rigs(out):
    write_topics(out / "models" / "rigs", ".json", {topic: dump(shapes) for topic, shapes in _shapes().items()})
