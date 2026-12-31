"""One still from each original battle shader for the offline picker."""
import base64
import json
from pathlib import Path
import struct
import sys
import zlib

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "first-pool"))
from identity_check import render


def chunk(tag, data):
    return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))


def portrait(frame):
    # The probe draws three 128px frames side by side. Keep the first one.
    rows = bytearray()
    for y in range(128):
        rows.append(0)
        start = 128 * 3 * 4 * y
        rows.extend(frame[start:start + 128 * 4])
    png = (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 128, 128, 8, 6, 0, 0, 0))
           + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))
    return base64.b64encode(png).decode()


out = Path("target/guest-test")
content = json.loads((out / "content.json").read_text())
palette = json.loads(Path("game/src/alchemy/ui.json").read_text())["colours"]
heroes = [{"name": h["name"], "house": content["abilities"][h["ability"]]["colour"]}
          for h in content["heroes"]]
raw = render(heroes, palette)
size = 128 * 128 * 3 * 4
assert len(raw) == len(heroes) * size
(out / "portraits.json").write_text(json.dumps({
    hero["name"]: portrait(raw[i * size:(i + 1) * size]) for i, hero in enumerate(heroes)
}))
