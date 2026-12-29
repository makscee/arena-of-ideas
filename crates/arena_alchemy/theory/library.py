"""The houses of Maks's 2024 game, written in the grammar of dream.py. A first library to put guests into."""
import copy
import base
from dream import TIER, ability, act, trigger
G = lambda t, me=False: act('give', t, me)
T = lambda t=None: act('take', t)
HIT = act('hit')
# colour: triggers (on, who, whose, takes), abilities (verbs), heroes (tier, name, trigger, side, ability). s and k are Battle Start and Strike.
HOUSES = {
    'blue': ([('hurt', 'front', 'theirs', None), ('strikes', 'near', 'ours', None)], [[HIT]],
             [(1, 'Passer', 'k', 'R', 0), (1, 'Gaffer', 's', 'R', 0), (2, 'Wizard', 0, 'R', 0), (3, 'Battle_Mage', 1, 'R', 0), (4, 'Director', 0, 'R', 0)]),
    'pink': ([('shield', 'near', 'ours', 'shield'), ('shield', 'opposite', 'theirs', 'shield')], [[G('shield')], [G('shield', True), HIT]],
             [(1, 'Keeper', 's', 'L', 0), (2, 'Guardian', 0, 'L', 0), (2, 'Protector', 1, 'L', 0), (3, 'Custodian', 'k', 'R', 1), (4, 'King', 0, 'R', 1)]),
    'orange': ([('body', 'any', 'ours', 'power')], [[G('body')], [G('thorns')]],
               [(1, 'Planter', 'k', 'U', 0), (1, 'Rose', 's', 'L', 1), (2, 'Spore', 0, 'U', 0), (3, 'Gardener', 0, 'L', 1), (4, 'Fruiter', 0, 'U', 0)]),
    'yellow': ([('marks', 'any', 'theirs', 'marks'), ('strikes', 'opposite', 'theirs', None)], [[G('marks')], [T(), HIT]],
               [(1, 'Sensor', 'k', 'R', 0), (1, 'Digger', 's', 'R', 0), (2, 'Detective', 0, 'R', 0), (3, 'Robber', 1, 'R', 1), (4, 'Saboteur', 0, 'R', 1)]),
    'teal': ([('hp', 'near', 'ours', 'hp'), ('hurt', 'near', 'ours', None)], [[G('hp')]],
             [(1, 'Physician', 's', 'L', 0), (2, 'Nurse', 1, 'L', 0), (2, 'Prepper', 'k', 'U', 0), (3, 'Booster', 0, 'L', 0), (4, 'Surgeon', 0, 'L', 0)]),
    'purple': ([('dies', 'near', 'ours', None)], [[T('body'), HIT], [G('plague'), G('thorns', True)]],
               [(1, 'Ritualist', 's', 'U', 0), (2, 'Henchman', 0, 'U', 0), (2, 'Cursed', 'k', 'R', 1), (3, 'Pit', 0, 'R', 1), (4, 'Harbinger', 0, 'U', 0)]),
    'green': ([('plague', 'any', 'theirs', 'plague'), ('dies', 'any', 'theirs', None)], [[G('plague')]],
              [(1, 'Injector', 'k', 'R', 0), (1, 'Virus', 's', 'R', 0), (2, 'Rat', 1, 'R', 0), (3, 'Famine', 0, 'R', 0), (4, 'Master', 0, 'R', 0)]),
    'brown': ([('power', 'near', 'ours', 'power'), ('hurt', 'me', 'ours', None)], [[G('power')]],
              [(1, 'Fighter', 1, 'U', 0), (2, 'Coach', 's', 'L', 0), (2, 'Commander', 0, 'L', 0), (3, 'Fodder', 1, 'L', 0), (4, 'Henchwoman', 0, 'L', 0)]),
    'red': ([('body', 'any', 'both', 'hp')], [[HIT, G('hp', True)]],
            [(1, 'Bat', 's', 'R', 0), (2, 'Leech', 'k', 'R', 0), (2, 'Gnat', 0, 'R', 0), (3, 'Bloodthinner', 'k', 'R', 0), (4, 'Lilith', 0, 'R', 0)]),
}
HOUSES['brown'][2][-1] = (4, 'Champion', 0, 'L', 0)
def library(law=None, only=None):
    c = copy.deepcopy(base.BASE)
    c['law'] = {'pipe': True, 'add': True, 'still': True, 'plain': True, **(law or {})}
    c['triggers'] = {k: c['triggers'][k] for k in ('start', 'strike')}
    c['abilities'], c['heroes'] = {}, []
    for i, (colour, (ts, abs_, heroes)) in enumerate(HOUSES.items()):
        for j, (on, who, whose, take) in enumerate(ts):
            c['triggers'][f'x{2 * i + j}'] = trigger(None, on, who, whose, take, colour)
        for j, a in enumerate(abs_):
            c['abilities'][f'y{2 * i + j}'] = ability(a, colour)
        for tier, name, t, side, a in heroes:
            tr = {'s': 'start', 'k': 'strike'}.get(t) or f'x{2 * i + t}'
            if side not in c['triggers'][tr]['sides']:
                side = 'U'
            p, hp, lv = TIER[tier]
            c['heroes'].append({'tier': tier, 'name': name, 'p': p, 'hp': hp, 'trigger': tr, 'side': side, 'ability': f'y{2 * i + a}', 'level': lv})
    return c
