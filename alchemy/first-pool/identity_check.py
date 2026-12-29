"""Audit the candidate identities, source expressions, UI and icon registry."""

import argparse
import collections
import contextlib
import csv
import io
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
import inventory
from reference import HOUSES

ROOT = inventory.ROOT
HERE = Path(__file__).resolve().parent
CLIENT = ROOT / "game/src/alchemy"


def check_sources():
    # Pin both the 1.8.2 units and the later expression catalogue.
    expected = io.StringIO()
    with contextlib.redirect_stdout(expected):
        inventory.main()
    originals = (HERE / "originals.csv").read_text()
    assert originals == expected.getvalue(), "originals.csv differs from the two pinned trees"
    catalog = inventory.VISUALS + "catalog.rs"
    assert (ROOT / catalog).read_text() == inventory.read(catalog), catalog
    with (HERE / "identities.csv").open(newline="") as f:
        reader = csv.DictReader(f)
        assert reader.fieldnames == "name house status reason original_house original_unit_path portrait_path".split()
        rows = list(reader)
    assert len(rows) == len({row["name"] for row in rows}) == 101
    forms = collections.defaultdict(list)
    for row, old in zip(rows, csv.DictReader(io.StringIO(originals)), strict=True):
        name, house = row["name"], row["house"]
        assert name == old["original_name"] and row["reason"].strip(), name
        assert house in HOUSES.values() and None not in row, name
        for key in ("original_house", "original_unit_path", "portrait_path"):
            assert row[key] == old[key], (name, key)
        original = old["original_house"].replace("Death Knights", "Death")
        if original in HOUSES.values():
            assert row["status"] == "reused" and house == original, name
        else:
            assert row["status"] == "reassigned", name
        path = row["portrait_path"]
        expr = (ROOT / path).read_text()
        assert expr == inventory.read(path), path
        forms[expr.strip()].append(row)
    for group in forms.values():
        assert len({r["house"] for r in group}) == len(group), [r["name"] for r in group]
    assert sum(r["status"] == "reused" for r in rows) == 75
    counts = collections.Counter(r["house"] for r in rows)
    assert set(counts) == set(HOUSES.values())
    print(f"101 identities, 75 reused, 26 reassigned, {len(forms)} distinct expressions")
    print(", ".join(f"{h} {counts[h]}" for h in HOUSES.values()))
    return rows


def check_ui(pool):
    expected = json.loads((HERE / "rules.json").read_text())
    rules = json.loads(pool.read_text()) if pool else expected
    ui = json.loads((CLIENT / "ui.json").read_text())
    assert len(expected["abilities"]) == 18 and len(expected["triggers"]) == 12
    triggers = set(expected["triggers"])
    if rules.get("rules_version") == 3 and "ehp" in rules["triggers"]:
        triggers.add("ehp")
        if "adebuff" in rules["triggers"]:
            triggers.update(("adebuff", "edebuff"))
    assert set(rules["abilities"]) == set(expected["abilities"])
    assert set(rules["triggers"]) == triggers
    table = (HERE.parent / "GAME.md").read_text().split("**Working roster.**")[1].split("\n\n")[1]
    roster = set()
    for line in table.splitlines()[2:]:
        _, house, names, *_ = line.split("|")
        roster.update((house.strip(), name.strip()) for name in names.split(","))
    assert {(HOUSES[a["colour"]], a["name"]) for a in rules["abilities"].values()} == roster
    palette = {house: ui["colours"][key] for key, house in HOUSES.items()}
    assert len(set(palette.values())) == 11
    assert all(re.fullmatch("[0-9a-f]{6}", rgb) for rgb in palette.values())
    kit = (CLIENT / "kit.rs").read_text()
    registered = re.findall(r'"([at]\w+)"', re.search(r"icons!\(([^)]*)\)", kit)[1])
    masks = {}
    for family in ("abilities", "triggers"):
        for key, part in rules[family].items():
            icon = family[0] + key
            assert registered.count(icon) == 1, icon
            mask = (CLIENT / "icons" / f"{icon}.alpha").read_bytes()
            assert len(mask) == 128 * 128 and min(mask) == 0 and max(mask) > 0, icon
            if family == "abilities":
                assert mask not in masks.values(), icon
                masks[key] = mask
            for target in part["sides"].values():
                labels = ui["whom"].get(f"{key}:{target}", ui["whom"][target])
                assert len(labels) == 2 and all(labels), (key, target)
    print(f"18 distinct ability masks, {len(triggers)} trigger masks, 11 colours and all target labels")
    return palette, expected["abilities"], masks


def check_pool(path, rows, abilities):
    pool = json.loads(path.read_text())
    assert pool["rules_version"] in (2, 3), path
    by_name = {r["name"]: r["house"] for r in rows}
    heroes = pool["heroes"]
    assert heroes and len(heroes) == len({h["name"] for h in heroes}), path
    for hero in heroes:
        key = hero["ability"]
        colour = pool["abilities"][key]["colour"]
        assert colour == abilities[key]["colour"] and by_name[hero["name"]] == HOUSES[colour], hero
    print(f"{path} · {len(heroes)} unique offers match their House and colour")


def render(rows, palette):
    # Link the same Cargo artifacts that were built for the native game.
    result = subprocess.check_output(
        ["cargo", "build", "--locked", "--offline", "-p", "arena", "--lib",
         "--message-format=json-render-diagnostics"], cwd=ROOT, text=True, timeout=1200)
    libs = {m["target"]["name"]: Path(f) for m in map(json.loads, result.splitlines())
            if m["reason"] == "compiler-artifact" for f in m["filenames"] if f.endswith(".rlib")}
    with tempfile.TemporaryDirectory() as tmp:
        exe = Path(tmp) / "identity_render"
        cmd = ["rustc", "--edition=2024", HERE / "identity_render.rs", "-o", exe,
               "-L", f"dependency={libs['bevy'].parent}"]
        for key in ("arena", "bevy", "wgpu"):
            cmd.extend(["--extern", f"{key}={libs[key]}"])
        subprocess.run(cmd, check=True, timeout=240, cwd=ROOT)
        sources = "".join(f"{r['name']} {palette[r['house']]}\n" for r in rows)
        return subprocess.check_output([exe], input=sources.encode(), timeout=240)


def inspect(out, rows, palette, abilities, masks):
    """Report occlusion of the host by every legal second layer, in both orders."""
    import numpy as np
    from base64 import b64encode
    from struct import pack
    import zlib

    raw = render(rows, palette)
    rgba = np.frombuffer(raw, np.uint8).reshape(len(rows), 128, 3, 128, 4)
    alpha = rgba[..., 3].reshape(len(rows), -1).astype(float) / 255
    frame_ink = rgba[..., 3].sum(axis=(1, 3)) / 255
    faint = sorted((frame_ink[i].min(), r["name"]) for i, r in enumerate(rows))
    print("Faintest samples in full-opacity pixels", [(n, round(v)) for v, n in faint[:4]])
    assert faint[0][0] > 0, f"blank frame: {faint[0][1]}"
    assert len({form.tobytes() for form in rgba}) == len(rows), "identical tinted forms"
    # A host pixel contributes its alpha times (1 - foreground alpha).
    visible = 1 - (alpha @ alpha.T) / alpha.sum(axis=1)[:, None]
    houses = np.array([r["house"] for r in rows])
    visible[houses[:, None] == houses] = np.inf
    pairs = sorted((float(visible[i, j]), i, j) for i, j in zip(*np.where(np.isfinite(visible))))
    out.mkdir(parents=True, exist_ok=True)
    with (out / "pairs.csv").open("w", newline="") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(["host", "guest", "host_alpha_retained"])
        for value, i, j in pairs:
            writer.writerow([rows[i]["name"], rows[j]["name"], f"{value:.5f}"])
    print(f"{len(rows)} tinted forms, 3 frames each, {len(pairs)} ordered cross-House pairs")
    print("Least host ink left", [(rows[i]["name"], rows[j]["name"], f"{v:.1%}") for v, i, j in pairs[:5]])

    # Embed the rendered pixels as PNG in a local sheet. Every pair sits at the
    # same centre, scale and clock as the settled layers in alchemy/look.rs.
    def tile(key, pixels):
        def chunk(tag, data):
            return pack(">I", len(data)) + tag + data + pack(">I", zlib.crc32(tag + data))
        data = b"".join(b"\0" + line.tobytes() for line in pixels)
        header = pack(">IIBBBBB", 128, 128, 8, 6, 0, 0, 0)
        png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(data)) + chunk(b"IEND", b"")
        return f'<image id="{key}" width="128" height="128" xlink:href="data:image/png;base64,{b64encode(png).decode()}"/>'

    def sheet(file, width, height, defs, body):
        file.write_text(f'<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" '
                        f'width="{width}" height="{height}" font-family="monospace" font-size="12" fill="white">'
                        f'<rect width="100%" height="100%" fill="#0b101a"/><defs>{defs}</defs>{body}</svg>')

    for frame in range(3):
        defs = "".join(tile(i, rgba[i, :, frame]) for i in range(len(rows)))
        body = ""
        for i, row in enumerate(rows):
            j = visible[i].argmin()
            body += (f'<g transform="translate({(i%5)*280+10} {(i//5)*160})">'
                     f'<use xlink:href="#{i}"/><use xlink:href="#{i}" x="132"/><use xlink:href="#{j}" x="132"/>'
                     f'<text y="143" fill="#{palette[row["house"]]}">{row["name"]}</text>'
                     f'<text x="132" y="143">+{rows[j]["name"]} {visible[i,j]:.0%}</text></g>')
        sheet(out / f"forms-{frame}.svg", 1400, 160*((len(rows)+4)//5), defs, body)

    defs = body = ""
    for i, (key, part) in enumerate(abilities.items()):
        rgb = bytes.fromhex(palette[HOUSES[part["colour"]]])
        pixels = b"".join(rgb + bytes([a]) for a in masks[key])
        defs += tile(key, np.frombuffer(pixels, np.uint8).reshape(128, 128, 4))
        body += (f'<g transform="translate({i%6*150+8} {i//6*100+6})">'
                 f'<use xlink:href="#{key}" transform="scale(.5)"/>'
                 f'<use xlink:href="#{key}" transform="translate(70 16) scale(.25)"/>'
                 f'<use xlink:href="#{key}" transform="translate(110 24) scale(.125)"/>'
                 f'<text x="6" y="79">{part["name"]}</text></g>')
    sheet(out / "icons.svg", 900, 300, defs, body)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pool", action="append", type=Path, default=[], help="additional v2/v3 content.json to audit")
    parser.add_argument("--render", type=Path, help="directory for native GPU sheets and pairs.csv (needs NumPy)")
    args = parser.parse_args()
    rows = check_sources()
    for path in args.pool or [None]:
        palette, abilities, masks = check_ui(path)
        if path:
            check_pool(path, rows, abilities)
    if args.render:
        inspect(args.render, rows, palette, abilities, masks)
