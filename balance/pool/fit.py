"""Optional type budget check. Pass a path to Arial.ttf or a compatible font."""
import re
import sys
from pathlib import Path
from PIL import ImageFont

here = Path(__file__).resolve().parent
title = ImageFont.truetype(str(here.parents[1] / 'assets/fonts/UnifrakturCook-Bold.ttf'), 26)
body = ImageFont.truetype(sys.argv[1] if len(sys.argv)>1 else '/System/Library/Fonts/Supplemental/Arial.ttf', 17)
names, lines = {}, {}
for row in (here / 'cards.md').read_text().splitlines():
    if not re.match(r'^\| [1-4] ', row):
        continue
    _, _, _, name, _, rule, _ = map(str.strip, row.split('|'))
    names[name] = title.getlength(name)
    assert names[name] <= 124, (name, names[name])
    # Reserve space for three-digit Values. "its V" denotes a target, not your stat.
    text = re.sub(r'(?<!its )\bV\b', '999', rule)
    block = ['']
    for word in text.split():
        trial = (block[-1] + ' ' + word).strip()
        if body.getlength(trial) <= 174:
            block[-1] = trial
        else:
            assert body.getlength(word) <= 174, word
            block.append(word)
    lines[name] = len(block)
    assert len(block) <= 2, (name, block)
print(f'{len(names)} faces, widest title {max(names.values()):.1f}px, longest pair {2*max(lines.values())} lines')
