"""Fresh nine-House tower pairs. The tested guest does not occur on either side of training."""

import argparse
from pathlib import Path

from candidates import probe, rights
from field import control, run_trial

if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--count", type=int, default=2)
    p.add_argument("--skip", type=int, default=0)
    a = p.parse_args()
    c = probe(rights(control()), safe=True)
    for i in range(a.skip, a.count):
        run_trial(a.out / str(i), c, 954000 + i * 10000, 264951 + i * 7919, 8, 1, 0.35, False)
