"""Save the comparison roster before a proposed addition. Never approve a proposal.

This also gives the first study a portable benchmark even when no addition
has been accepted. Keep both histories but none of the trial results for the
pending offer. See INTAKE.md.
"""

import argparse
from pathlib import Path

from assess import profile
from intake import lineage
from proposals import digest, keep, read
from shop_limits import settings


def preserve(source, destination):
    source, destination = source.resolve(), destination.resolve()
    if source == destination or source in destination.parents:
        raise ValueError("place the reference outside the study")
    if (
        destination.exists()
        and any(destination.iterdir())
        and not (destination / "reference-only.json").is_file()
    ):
        raise ValueError("use an empty directory")
    # Check the panel identities and both complete histories before taking
    # their matching prefixes. A canceled or partial run cannot be an input.
    lineage(source)
    receipt = read(source / "request.json")
    before = read(source / "original.json")
    history = read(source / "history.json")
    previous = read(source / "limits/archive.json")
    spec = read(source / "limits/settings.json")
    settings(spec)
    key = digest(before)
    ids = [r["id"] for r in history["series"]]
    if (
        receipt["mode"] != "full"
        or receipt["base"] != key
        or len(ids) < 2
        or ids[-2:] != [key, receipt["trial"]]
    ):
        raise ValueError("the two final records must match a full comparison")
    blocks = {str(b) for b in range(profile(False)["blocks"])}
    if len(history["panels"]) != len(blocks):
        raise ValueError("incomplete set of opponents")
    for row, ext in zip(history["series"], previous["series"], strict=True):
        if set(row["results"]) != blocks or set(ext["fields"]) != blocks:
            raise ValueError("incomplete benchmark")
        if len(row["access"]) != row["offers"] or any(
            set(a) != blocks for a in row["access"].values()
        ):
            raise ValueError("incomplete access data")
    h = {**history, "status": "reference measurements only", "series": history["series"][:-1]}
    extended = {**previous, "series": previous["series"][:-1]}
    proof = {"parent": key, "archives": [digest(h), digest(extended)], "settings": digest(spec)}
    keep(destination / "reference-only.json", proof)
    keep(destination / "proposal.json", before)
    keep(destination / "history.json", h)
    keep(destination / "limits/archive.json", extended)
    keep(destination / "limits/settings.json", spec)
    lineage(destination)
    return len(before["heroes"])


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("study", type=Path)
    p.add_argument("destination", type=Path)
    args = p.parse_args()
    try:
        n = preserve(args.study, args.destination)
    except (ValueError, TypeError, KeyError, OSError) as exc:
        p.exit(2, f"Cannot preserve this reference. {exc}\n")
    print(f"Saved the previous {n} heroes. The last proposal is excluded.")
    print("Use --parent", args.destination)
