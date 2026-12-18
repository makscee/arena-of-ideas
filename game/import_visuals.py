"""Translate the 2024 assets/ron unit visuals into editable Visual Lab files."""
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


def is_name(node, expected):
    if expected == "None":
        return isinstance(node, ast.Constant) and node.value is None
    return isinstance(node, ast.Name) and node.id == expected


def extract_representation(text):
    rep = text.split("representation:", 1)[1]
    out, depth, started = [], 0, False
    for line in rep.splitlines():
        out.append(line)
        depth += line.count("(") - line.count(")")
        if "(" in line:
            started = True
        if started and depth <= 0:
            break
    return "\n".join(out).strip().rstrip(",")


def parse_ron(source):
    # Convert RON structs/maps to Python call syntax without touching string literals.
    out, i, n = [], 0, len(source)
    while i < n:
        c = source[i]
        if c == '"':
            j = i + 1
            while j < n and source[j] != '"':
                if source[j] == "\\":
                    j += 1
                j += 1
            out.append(source[i:j + 1])
            i = j + 1
        elif c == "{":
            out.append("Map(")
            i += 1
        elif c == "}":
            out.append(")")
            i += 1
        elif c == "(":
            prev = "".join(out).rstrip()
            if not prev or not (prev[-1].isalnum() or prev[-1] == "_"):
                out.append("Rec(")
            else:
                out.append("(")
            i += 1
        elif c == ":":
            out.append("=")
            i += 1
        else:
            out.append(c)
            i += 1
    return ast.parse("".join(out), mode="eval").body


def fmt_num(val):
    if isinstance(val, float) and val == 0.0:
        return "0.0"
    return str(val)


def number(n, env=None, index_override=None, parent=0):
    env = env or {}
    if isinstance(n, ast.Name):
        names = dict(
            Index=index_override if index_override is not None else "Index",
            GT="Time",
            Beat="sin(Time)",
            Zero="0.0",
            PI="3.1415927",
            PI2="6.2831855",
        )
        if n.id not in names:
            raise Unsupported(n.id)
        return names[n.id]
    op = call(n)
    if op in ("F", "I"):
        return fmt_num(ast.literal_eval(n.args[0]))
    if op == "OwnerState":
        var = ast.unparse(n.args[0])
        if var == "Index":
            return index_override if index_override is not None else "Index"
        if var in env:
            return number(env[var], env, index_override, parent)
        raise Unsupported(f"OwnerState({var})")
    if op == "Context":
        var = ast.unparse(n.args[0])
        if var in env:
            return number(env[var], env, index_override, parent)
        raise Unsupported(f"Context({var})")
    if op in ("Abs", "Sin", "Cos", "Max", "Floor", "Even"):
        args = ", ".join(number(a, env, index_override) for a in n.args)
        return f"{op.lower()}({args})"
    if op == "Equals":
        a, b = (number(x, env, index_override) for x in n.args)
        return f"eq({a}, {b})"
    if op == "If":
        c, t, e = (number(x, env, index_override) for x in n.args)
        return f"If({c}, {t}, {e})"
    if op == "RandomF":
        arg = n.args[0]
        if is_name(arg, "Owner"):
            idx = index_override if index_override is not None else "Index"
            return f"rand({idx} + 100.0)"
        return f"rand({number(arg, env, index_override)})"
    if op not in ("Mul", "Sum", "Sub", "Div"):
        raise Unsupported(op)
    symbol = dict(Mul="*", Sum="+", Sub="-", Div="/")[op]
    prec = 2 if op in ("Mul", "Div") else 1
    lhs, rhs = n.args
    expr = f"{number(lhs, env, index_override, prec)} {symbol} {number(rhs, env, index_override, prec + 1)}"
    return f"({expr})" if prec < parent else expr


def is_vec2(n):
    if isinstance(n, ast.Name):
        return False
    op = call(n)
    if op in ("V2", "Vec2E", "Vec2EE", "UnitVec"):
        return True
    if op in ("Sum", "Sub", "Mul"):
        return any(is_vec2(a) for a in n.args)
    return False


def bin_expr(op, lhs, rhs, parent=0):
    symbol = dict(Mul="*", Sum="+", Sub="-", Div="/")[op]
    prec = 2 if op in ("Mul", "Div") else 1
    expr = f"{lhs} {symbol} {rhs}"
    return f"({expr})" if prec < parent else expr


def wrap_prec(expr, min_prec):
    # Parenthesize top-level additive expressions when placing inside * or /.
    if min_prec < 2:
        return expr
    depth = 0
    for i, c in enumerate(expr):
        if c == "(":
            depth += 1
        elif c == ")":
            depth -= 1
        elif depth == 0 and c in "+-" and i > 0 and expr[i - 1] == " ":
            return f"({expr})"
    return expr


def vec2_expr(n, env=None, index_override=None):
    env = env or {}
    if isinstance(n, ast.Name):
        s = number(n, env, index_override)
        return s, s
    op = call(n)
    if op == "V2":
        return fmt_num(ast.literal_eval(n.args[0])), fmt_num(ast.literal_eval(n.args[1]))
    if op == "Vec2E":
        s = number(n.args[0], env, index_override)
        return s, s
    if op == "Vec2EE":
        return (
            number(n.args[0], env, index_override),
            number(n.args[1], env, index_override),
        )
    if op == "UnitVec":
        a = number(n.args[0], env, index_override)
        return f"cos({a})", f"sin({a})"
    if op in ("Sum", "Sub", "Mul"):
        a, b = n.args
        va, vb = is_vec2(a), is_vec2(b)
        if not va and not vb:
            s = number(n, env, index_override)
            return s, s
        ax, ay = vec2_expr(a, env, index_override)
        bx, by = vec2_expr(b, env, index_override)
        prec = 2 if op == "Mul" else 1
        return (
            bin_expr(op, wrap_prec(ax, prec), wrap_prec(bx, prec + (1 if op == "Sub" else 0))),
            bin_expr(op, wrap_prec(ay, prec), wrap_prec(by, prec + (1 if op == "Sub" else 0))),
        )
    s = number(n, env, index_override)
    return s, s


def offset(shape, node, env=None, index_override=None):
    env = env or {}
    op = call(node)
    if op == "Sum":
        for arg in node.args:
            shape = offset(shape, arg, env, index_override)
        return shape
    if op == "Vec2EE":
        x, y = (number(a, env, index_override) for a in node.args)
        return f"Shift({shape}, {x}, {y})"
    if op == "Mul":
        a, b = node.args
        if isinstance(b, ast.Call) and call(b) == "UnitVec":
            a, b = b, a
        if isinstance(a, ast.Call) and call(a) == "UnitVec":
            return f"Polar({shape}, {number(a.args[0], env, index_override)}, {number(b, env, index_override)})"
        # Detect Mul(Vec2EE(Cos(angle), Sin(angle)), dist) -> Polar(shape, angle, dist)
        v, s = (a, b) if is_vec2(a) else (b, a)
        if (
            isinstance(v, ast.Call)
            and call(v) == "Vec2EE"
            and isinstance(v.args[0], ast.Call)
            and isinstance(v.args[1], ast.Call)
            and call(v.args[0]) == "Cos"
            and call(v.args[1]) == "Sin"
            and ast.unparse(v.args[0].args[0]) == ast.unparse(v.args[1].args[0])
        ):
            ang = number(v.args[0].args[0], env, index_override)
            return f"Polar({shape}, {ang}, {number(s, env, index_override)})"
        x, y = vec2_expr(node, env, index_override)
        return f"Shift({shape}, {x}, {y})"
    raise Unsupported("vector " + op)


def hex_rgba(raw):
    h = raw.lstrip("#")
    if len(h) == 6:
        r, g, b, a = int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16), 255
    elif len(h) == 8:
        r, g, b, a = int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16), int(h[6:8], 16)
    else:
        raise Unsupported(f"HexColor({raw})")
    def ch(v):
        if v == 0:
            return "0.0"
        if v == 255:
            return "1.0"
        return f"{round(v / 255.0, 4)}"
    return f"Rgba({ch(r)}, {ch(g)}, {ch(b)}, {ch(a)})"


def color_expr(node):
    op = call(node)
    if op in ("OwnerState", "Context") and ast.unparse(node.args[0]) == "Color":
        return "UnitColor"
    if op == "HexColor":
        return hex_rgba(ast.literal_eval(node.args[0]))
    raise Unsupported(f"color {op}")


def apply_transforms(shape, transforms, env, index_override=None):
    if "Rotation" in transforms:
        shape = f"Rotate({shape}, {number(transforms['Rotation'], env, index_override)})"
    if "Offset" in transforms:
        shape = offset(shape, transforms["Offset"], env, index_override)
    return shape


def convert_node(data_node):
    data = fields(data_node)
    transforms = fields(data["mapping"]) if "mapping" in data else {}
    allowed_keys = {"Rotation", "Offset", "T", "Delta"}
    if transforms.keys() - allowed_keys:
        raise Unsupported("custom state")
    env = {k: transforms[k] for k in ("T", "Rotation") if k in transforms}
    count = ast.literal_eval(data["count"]) if "count" in data else 0

    layers = []
    mat_node = data["material"]
    if not is_name(mat_node, "None"):
        mat_op = call(mat_node)
        mat = fields(mat_node)
        if mat_op == "Curve":
            if mat.get("dilations") and mat["dilations"].elts:
                raise Unsupported("curve dilations")
            dx, dy = vec2_expr(transforms["Delta"], env) if "Delta" in transforms else ("0.0", "0.0")
            curvature = number(mat["curvature"], env)
            thickness = number(mat["thickness"], env)
            aa = number(mat["aa"], env)
            alpha = number(mat["alpha"], env)
            result = f"Curve({dx}, {dy}, {curvature}, {thickness}, {aa}, {alpha})"
            result = apply_transforms(result, transforms, env)
            if count > 1:
                result = f"Repeat({result}, {count})"
            result = f"Color({result}, {color_expr(mat['color'])})"
            layers.append(result)
        elif mat_op == "Shape":
            shape = mat["shape"]
            if call(shape) == "Circle":
                result = f"Disk({number(fields(shape)['radius'], env)})"
            elif call(shape) == "Rectangle":
                w, h = vec2_expr(fields(shape)["size"], env)
                result = f"Square({w})" if w == h else f"Rectangle({w}, {h})"
            else:
                raise Unsupported("shape")
            padding = number(mat["padding"], env)
            alpha = number(mat["alpha"], env)
            style = mat["shape_type"]
            if is_name(style, "Opaque"):
                result = f"Fill({result}, {padding}, {alpha})"
            elif call(style) == "Line":
                width = number(fields(style)["thickness"], env)
                result = f"Stroke({result}, {width}, {padding}, {alpha})"
            else:
                raise Unsupported("stroke")

            fill = mat["fill"]
            fill_op = call(fill)
            fill_fields = fields(fill)
            solid_color = None
            if fill_op == "Solid":
                solid_color = color_expr(fill_fields["color"])
            elif fill_op == "GradientLinear":
                x1, y1 = vec2_expr(fill_fields["point1"], env)
                x2, y2 = vec2_expr(fill_fields["point2"], env)
                p1, p2 = (number(e, env) for e in fill_fields["parts"].elts)
                c1, c2 = (color_expr(e) for e in fill_fields["colors"].elts)
                result = f"LinearGradient({result}, {x1}, {y1}, {x2}, {y2}, {p1}, {p2}, {c1}, {c2})"
            elif fill_op == "GradientRadial":
                cx, cy = vec2_expr(fill_fields["center"], env)
                rad = number(fill_fields["radius"], env)
                p1, p2 = (number(e, env) for e in fill_fields["parts"].elts)
                c1, c2 = (color_expr(e) for e in fill_fields["colors"].elts)
                result = f"RadialGradient({result}, {cx}, {cy}, {rad}, {p1}, {p2}, {c1}, {c2})"
            else:
                raise Unsupported("fill " + fill_op)

            fbm_node = mat.get("fbm")
            if fbm_node is not None and not is_name(fbm_node, "None"):
                if call(fbm_node) == "Some":
                    fbm_node = fbm_node.args[0]
                fbm = fields(fbm_node)
                octaves = number(fbm["octaves"], env)
                lacunarity = number(fbm["lacunarity"], env)
                gain = number(fbm["gain"], env)
                strength = number(fbm["strength"], env)
                ox, oy = vec2_expr(fbm["offset"], env)
                result = f"Fbm({result}, {octaves}, {lacunarity}, {gain}, {strength}, {ox}, {oy})"

            result = apply_transforms(result, transforms, env)
            if count > 1:
                result = f"Repeat({result}, {count})"
            if solid_color is not None:
                result = f"Color({result}, {solid_color})"
            layers.append(result)
        else:
            raise Unsupported("material " + mat_op)

    if "children" in data:
        for child_node in data["children"].elts:
            child_expr = convert_node(child_node)
            # In 2024 Representation::unpack_children, children attach to copy 0 of parent.
            child_expr = apply_transforms(child_expr, transforms, env, index_override="0.0")
            layers.append(child_expr)

    if not layers:
        raise Unsupported("empty representation")
    if len(layers) == 1:
        return layers[0]
    return f"Combine({', '.join(layers)})"


def convert(text):
    rep = extract_representation(text)
    tree = parse_ron(rep)
    return convert_node(tree) + "\n"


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
            hp_match = re.search(r"\bhp:\s*(-?\d+)", text)
            pwr_match = re.search(r"\bpwr:\s*(-?\d+)", text)
            rarity_match = re.search(r"\brarity:\s*(\d+)", text)
            hp = int(hp_match[1]) if hp_match else 1
            pwr = int(pwr_match[1]) if pwr_match else 1
            rarity = int(rarity_match[1]) if rarity_match else 0
            # Preserve the two hand-ported expressions and their editing examples.
            if stem not in ("rose", "fighter"):
                generated[f"{stem}.expr"] = convert(text)
            entries.append(
                f'    Visual {{ name: {json.dumps(name)}, house: {json.dumps(house[1])}, '
                f'source: include_str!("{stem}.expr"), srgb: {color}, hp: {hp}, pwr: {pwr}, rarity: {rarity} }},'
            )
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
