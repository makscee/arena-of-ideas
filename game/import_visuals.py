"""Translate the supported subset of 2024 assets/ron into editable Visual Lab files."""
import argparse
import ast
import io
import json
import re
import subprocess
import tarfile
from collections import defaultdict
from pathlib import Path

OUT = Path(__file__).resolve().parent / "assets/visuals"
# Arena 1.8.2, 11 November 2024. The live game does not need the old checkout.
REVISION = "aaa319acf7fc1eed930d97959b9982d439a948b6"


def originals():
    archive = subprocess.check_output(
        ["git", "archive", REVISION, "assets/ron/heroes", "assets/ron/houses"],
        cwd=OUT.parents[2],
    )
    with tarfile.open(fileobj=io.BytesIO(archive)) as files:
        return {Path(f.name).name: files.extractfile(f).read().decode()
                for f in files if f.isfile()}


class Unsupported(Exception):
    pass


def call(node):
    if not isinstance(node, ast.Call) or not isinstance(node.func, ast.Name):
        raise Unsupported(ast.unparse(node))
    return node.func.id


def fields(node):
    return {k.arg: k.value for k in node.keywords}


def number(n, parent=0):
    if isinstance(n, ast.Name):
        names = dict(Index="Index", GT="Time", Beat="sin(Time)", Zero="0.0",
                     PI="3.1415927", PI2="6.2831855")
        if n.id not in names:
            raise Unsupported(n.id)
        return names[n.id]
    op = call(n)
    if op in ("F", "I"):
        return str(ast.literal_eval(n.args[0]))
    if op == "OwnerState" and ast.unparse(n.args[0]) == "Index":
        return "Index"
    if op in ("Abs", "Sin", "Cos", "Max"):
        return op.lower() + "(" + ", ".join(map(number, n.args)) + ")"
    if op not in ("Mul", "Sum", "Sub", "Div"):
        raise Unsupported(op)
    symbol = dict(Mul="*", Sum="+", Sub="-", Div="/")[op]
    prec = 2 if op in ("Mul", "Div") else 1
    lhs, rhs = n.args
    expr = f"{number(lhs, prec)} {symbol} {number(rhs, prec + 1)}"
    return f"({expr})" if prec < parent else expr


def offset(shape, node):
    op = call(node)
    if op == "Sum":
        for arg in node.args:
            shape = offset(shape, arg)
        return shape
    if op == "Vec2EE":
        x, y = map(number, node.args)
        return f"Shift({shape}, {x}, {y})"
    if op == "Mul":
        a, b = node.args
        if call(b) == "UnitVec":
            a, b = b, a
        if call(a) == "UnitVec":
            return f"Polar({shape}, {number(a.args[0])}, {number(b)})"
    raise Unsupported("vector " + op)


def convert(text):
    # Parse only the representation, never hero triggers or abilities.
    rep = text.split("representation:", 1)[1]
    if "Gradient" in rep:
        raise Unsupported("gradients")
    if "Curve(" in rep:
        raise Unsupported("curves")
    if "children: []" not in rep or rep.count("material:") != 1:
        raise Unsupported("layered visuals")
    if "fbm: None" not in rep:
        raise Unsupported("FBM")
    if "RandomF(" in rep:
        raise Unsupported("seeded random")
    if "fill: Solid(color: OwnerState(Color))" not in rep:
        raise Unsupported("other fills")
    # These RON records contain named calls, numbers and a transform map.
    # Convert field syntax to keyword arguments, then read the AST without eval.
    rep = re.match(r"\s*(\(.*?count:\s*\d+,?\s*\))", rep, re.S)
    if not rep:
        raise Unsupported("other representation")
    record = re.sub(r"(\w+):", r"\1=", rep[1].replace("{", "Map(").replace("}", ")"))
    data = fields(ast.parse("Rep" + record, mode="eval").body)
    material = fields(data["material"])
    shape = material["shape"]
    if call(shape) == "Circle":
        result = f"Disk({number(fields(shape)['radius'])})"
    elif call(shape) == "Rectangle":
        size = fields(shape)["size"]
        if call(size) == "V2":
            w, h = [str(ast.literal_eval(a)) for a in size.args]
        elif call(size) == "Vec2E":
            w = h = number(size.args[0])
        elif call(size) == "Vec2EE":
            w, h = map(number, size.args)
        else:
            raise Unsupported("rectangle size")
        result = f"Square({w})" if w == h else f"Rectangle({w}, {h})"
    else:
        raise Unsupported("shape")
    padding, alpha = number(material["padding"]), number(material["alpha"])
    style = material["shape_type"]
    if ast.unparse(style) == "Opaque":
        result = f"Fill({result}, {padding}, {alpha})"
    elif call(style) == "Line":
        width = number(fields(style)["thickness"])
        result = f"Stroke({result}, {width}, {padding}, {alpha})"
    else:
        raise Unsupported("stroke")
    transforms = fields(data["mapping"])
    if transforms.keys() - {"Rotation", "Offset"}:
        raise Unsupported("custom state")
    if "Rotation" in transforms:
        result = f"Rotate({result}, {number(transforms['Rotation'])})"
    if "Offset" in transforms:
        result = offset(result, transforms["Offset"])
    count = ast.literal_eval(data["count"])
    if count > 1:
        result = f"Repeat({result}, {count})"
    return f"Color({result}, UnitColor)\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true", help="regenerate imported files")
    args = parser.parse_args()
    files = originals()
    houses, generated = {}, {}
    for filename, text in files.items():
        if not filename.endswith(".house.ron"):
            continue
        name = re.search(r'name: "([^"]+)"', text)[1]
        houses[name] = re.search(r'color: \("#(\w{6})"', text)[1]
    entries, skipped = [], defaultdict(list)
    for filename, text in sorted(files.items()):
        if not filename.endswith(".unit.ron"):
            continue
        name = re.search(r'name: "([^"]+)"', text)[1]
        stem = filename.removesuffix(".unit.ron")
        try:
            house = re.search(r'houses: \["([^"]+)"\]', text)
            if not house or house[1] not in houses:
                raise Unsupported("owner")
            color = list(bytes.fromhex(houses[house[1]]))
            # Preserve the two hand-ported expressions and their editing examples.
            if stem not in ("rose", "fighter"):
                generated[f"{stem}.expr"] = convert(text)
            entries.append(f'    Visual {{ name: {json.dumps(name)}, source: include_str!("{stem}.expr"), srgb: {color} }},')
        except Unsupported as exc:
            skipped[str(exc)].append(name)
    if not entries:
        raise ValueError("No matching original heroes")
    generated["catalog.rs"] = "&[\n" + "\n".join(entries) + "\n]\n"
    changed = []
    for filename, source in generated.items():
        path = OUT / filename
        if args.write:
            path.write_text(source)
        elif not path.exists() or path.read_text() != source:
            changed.append(filename)
    print(len(entries), "available")
    for reason, names in sorted(skipped.items()):
        print(f"{reason} ({len(names)}):", ", ".join(names))
    if changed:
        raise SystemExit("Different from the 2024 import: " + ", ".join(changed))


if __name__ == "__main__":
    main()
