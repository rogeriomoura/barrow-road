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
import preview

MODELS = {
    "wolf": lambda: beasts.wolf(0x6B5134, 0x3E2C1C),  # model
    "human": people.human,  # model
}

BEAST_VIEWS = [(None, 0, 90), (None, 0, 35), ("walk", 0.2, 60), ("walk", 0.7, 60), ("attack", 0.45, 60), ("die", 1.0, 60)]
VIEWS = {"human": people.VIEWS}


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
        if folder:
            views = VIEWS.get(name, BEAST_VIEWS)
            hide = people.HIDDEN if name == "human" else ()
            preview.sheet(folder / f"{name}.png", views, hide=hide, tints=people.PREVIEW_TINTS)


main()
