"""Fresh nine-House tower pairs. The tested guest does not occur on either side of training."""

import argparse
from pathlib import Path

from candidates import probe, profile, rights
from field import control, run_trial

if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--count", type=int, default=2)
    p.add_argument("--skip", type=int, default=0)
    p.add_argument("--offset", type=int, default=0, help="first field in the sequence")
    p.add_argument("--adjusted", action="store_true")
    a = p.parse_args()
    c = probe(profile("9-stats-2371-8") if a.adjusted else rights(control()), safe=True)
    for i in range(a.skip, a.count):
        j = i + a.offset
        run_trial(a.out / str(i), c, 954000 + j * 10000, 264951 + j * 7919, 8, 1, 0.35, False)
