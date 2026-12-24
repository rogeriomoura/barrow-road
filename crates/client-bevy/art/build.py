"""Sculpts every model and writes it to assets/models.

    blender -b --factory-startup -P art/build.py -- [names...] [--preview DIR]
"""

import pathlib
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.dont_write_bytecode = True

import beasts
import clay
import people
import places
import preview
import props

MODELS = {
    "wolf": lambda: beasts.wolf(0x6B5134, 0x3E2C1C),  # model
    "dire_wolf": lambda: beasts.wolf(0x4A4C55, 0x1E1F26, 1.35, 0xD8402A),  # model
    "fox": beasts.fox,  # model
    "boar": beasts.boar,  # model
    "rat": beasts.rat,  # model
    "bear": beasts.bear,  # model
    "spider": beasts.spider,  # model
    "human": people.human,  # model
    "props": lambda: (props.everything(), places.everything()),  # model
}

VIEWS = [(None, 0, 90), (None, 0, 35), ("walk", 0.2, 60), ("walk", 0.7, 60), ("attack", 0.25, 60), ("attack", 0.45, 60), ("die", 1.0, 60)]


def main():
    args = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    folder = None
    if "--preview" in args:
        at = args.index("--preview")
        folder = pathlib.Path(args[at + 1])
        del args[at : at + 2]
    for name in args or MODELS:
        start = time.time()
        clay.fresh()
        MODELS[name]()
        out = HERE.parent / "assets" / "models" / f"{name.replace(' ', '_')}.glb"
        clay.export(out)
        print(f"MODEL {name}: {clay.triangles()} triangles, {out.stat().st_size // 1024} KiB, {time.time() - start:.1f}s")
        if folder and name != "props":
            preview.sheet(folder / f"{name}.png", VIEWS)


main()
