"""Builds the quest atlas: the map, the quest lines and every conversation.

usage: python3 scripts/atlas.py [--open]

Two ignored tests play the game's own dialogue and write what they found to
target/atlas/. This joins them, finds the source line behind each spoken line,
and fills scripts/atlas.html in to make target/atlas/index.html: one file that
opens from disk.
"""

import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "target" / "atlas"
WORLD = ROOT / "crates" / "server" / "src" / "world"
SPOKEN = [
    *sorted((WORLD / "quests").glob("*.rs")),
    *(WORLD / name for name in ("dialogue.rs", "shop.rs", "bank.rs", "schedule.rs", "meetings.rs", "combat.rs")),
]
LITERAL = re.compile(r'"((?:[^"\\]|\\.)*)"')
HOLE = re.compile(r"\{[^{}]*\}")
PROSE = re.compile(r"^[A-Z{].*(\s.*|[.?!])$")
# Files whose other prose is about counters and boxes, not something said.
PLAIN = {"shop.rs", "bank.rs", "schedule.rs", "meetings.rs", "combat.rs"}
SYSTEM = "Channel::System"
# A format string with less wording than this would match almost any line.
LEAST = 6

ARCS = [
    ("The Bandit's Seal", ["barrow_road", "seal", "ledger", "tally", "ambush", "carter", "lantern", "letter"]),
    ("Sela's Forge", ["quarry", "edge", "redblade", "bellows", "deep_cut", "watch_mail", "warden_blade"]),
    ("The Quiet Stone", ["locket", "bones", "ward", "wake", "thane", "herbs", "waystone"]),
    ("Wheel and Water", ["catch", "supper", "eels", "smokerack", "harvest", "hides", "millrace"]),
    ("On their own", ["timber", "watch", "stones", "rope", "wolves"]),
]


def export():
    subprocess.run(
        ["cargo", "test", "--release", "--quiet", "write_atlas", "--", "--ignored"],
        cwd=ROOT,
        check=True,
        stdout=subprocess.DEVNULL,
    )
    return [json.loads((OUT / f"{side}.json").read_text()) for side in ("server", "client")]


def literals():
    """Every piece of prose in the dialogue code, where it is, and whether it
    is a plain system message rather than part of a conversation."""
    for path in SPOKEN:
        rows = path.read_text().splitlines()
        for number, line in enumerate(rows, 1):
            told = path.name in PLAIN or any(SYSTEM in row for row in rows[max(0, number - 2) : number])
            if line.lstrip().startswith("//"):
                continue
            for found in LITERAL.finditer(line):
                text = found.group(1).replace('\\"', '"')
                if PROSE.match(text):
                    yield text, f"{path.relative_to(ROOT)}:{number}", told


def spoken(server):
    """Every line and option the export holds."""
    for scene in server["scenes"]:
        for page in scene["pages"]:
            yield page["text"]
            for option in page["options"]:
                yield option["say"]
                yield from option["log"]
    for deed in server["deeds"]:
        yield from deed["log"]
    for person in server["folk"]:
        if person["door"]:
            yield person["door"]["knocked"]
            yield person["door"]["woken"]
    talk = server["overheard"]
    for exchange in talk["small_talk"] + [row for pair in talk["between"] for row in pair[2]]:
        yield from exchange


def locate(server):
    """Pairs each spoken line with its source, and lists prose nobody spoke."""
    lines = sorted(set(spoken(server)))
    sources, loose = {}, []
    for text, where, told in literals():
        parts = HOLE.split(text)
        if len(parts) > 1 and len("".join(parts).strip()) < LEAST:
            continue
        shape = re.compile(".+?".join(re.escape(part) for part in parts) + r"\Z", re.S)
        hits = [text] if len(parts) == 1 and text in lines else [line for line in lines if shape.match(line)]
        for line in hits:
            sources.setdefault(line, [])
            if where not in sources[line]:
                sources[line].append(where)
        if not hits and not told and " " in text:
            loose.append({"text": text, "at": where})
    return sources, loose


def main():
    server, client = export()
    quests = {quest["id"] for quest in server["quests"]}
    placed = [quest for _, line in ARCS for quest in line]
    if set(placed) != quests or len(placed) != len(quests):
        sys.exit(f"ARCS in scripts/atlas.py is out of date: {sorted(quests ^ set(placed))}")
    sources, loose = locate(server)
    data = {
        **server,
        **client,
        "arcs": [{"name": name, "quests": line} for name, line in ARCS],
        "sources": sources,
        "loose": loose,
    }
    page = (ROOT / "scripts" / "atlas.html").read_text()
    packed = json.dumps(data, ensure_ascii=False, separators=(",", ":")).replace("<", "\\u003c")
    target = OUT / "index.html"
    target.write_text(page.replace("/*ATLAS*/null", packed, 1))
    lines = set(spoken(server))
    print(f"{target}: {len(quests)} quests, {len(server['scenes'])} scenes, {len(lines)} lines")
    print(f"{len(loose)} lines in the code that no scene reaches")
    if "--open" in sys.argv[1:]:
        subprocess.run(["open", str(target)], check=False)


if __name__ == "__main__":
    main()
