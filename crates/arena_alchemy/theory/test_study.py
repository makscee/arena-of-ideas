"""Checks on the paired inputs, independent of the Rust simulations."""
import json
import unittest

import dream
import guest
from library import library


class PairedInputs(unittest.TestCase):
    def test_same_roster(self):
        for i in range(4):
            ref = dream.dream(i, [])
            for arm in ('filter', 'other', 'pipe', 'own', 'plain'):
                alt = dream.dream(i, [arm])
                self.assertEqual(ref['budget'], 10)
                self.assertEqual(alt['budget'], 10)
                self.assertEqual(ref['heroes'], alt['heroes'])
                self.assertEqual(ref['abilities'], alt['abilities'])
                for h in alt['heroes']:
                    self.assertIn(h['side'], alt['triggers'][h['trigger']]['sides'])
            swapped = dream.dream(i, ['own'])
            self.assertCountEqual([v['name'] for v in ref['triggers'].values()],
                                  [v['name'] for v in swapped['triggers'].values()])

    def test_guest_slots_do_not_overwrite_existing_content(self):
        home = library()
        for i in range(12):
            c, mine = guest.guest(home, i)
            self.assertEqual(mine, {'x20', 'x21', 'y20', 'y21'})
            self.assertEqual(c['heroes'][:-4], home['heroes'])
            for table in ('triggers', 'abilities'):
                self.assertEqual({k:v for k,v in c[table].items() if k not in mine}, home[table])
            self.assertEqual(home, library())

    def test_frequency_is_optional(self):
        a, b = library(), library()
        line = 'pieces 10 ' + json.dumps({'t X13': 10, 't Strike': 1})
        dream.turn(a, line, every=True)
        dream.turn(b, line, every=False)
        self.assertEqual(a['triggers']['x13']['hear']['every'], 2)
        self.assertNotIn('every', b['triggers']['x13']['hear'])
        self.assertLess(b['triggers']['x13']['mult'][0], 8)
        self.assertEqual(a['triggers']['strike'], b['triggers']['strike'])
