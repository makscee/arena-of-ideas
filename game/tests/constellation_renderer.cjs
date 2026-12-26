// Use the same user input and immutable frame probe as the full walk.
const assert = require('node:assert/strict');

module.exports = async function checkRenderer(h) {
  // Start on the wide graph with Colour off. Even a well too small for 15 px
  // circles must open the complete graph without requiring a hover.
  for (const width of [66, 96, 132]) {
    await h.press('inspect-well-' + width);
    await h.waitState(() => window.arenaReview.controls.some(([k]) => k === 'inspect-shot'),
      null, 'expand ' + width);
    const card = await h.state();
    assert.equal(card.graphs[0].nodes, 6);
    assert.equal(card.graphs[0].painted_edges, 5);
    assert.ok(card.graphs[0].circle_d >= 15);
    const labels = card.text_rects.map(([s]) => s);
    for (const label of ['WHEN', 'attacker', 'that ally', 'hit', 'block', 'its attacker'])
      assert.ok(labels.includes(label), label + ' missing on ' + width);
    await h.check('wide-inspect-' + width);
    await h.press('inspect-heal');
    await h.waitState(() => window.arenaReview.card_key === 'heal', null, 'read far column');
    await h.check('wide-heal-' + width);
    await h.press('inspect-shot');
    await h.waitState(() => window.arenaReview.card_key === 'shot', null, 'read Missile');
    if (width === 66) {
      await h.shot('wide-inspect');
      await h.press('card-rules');
      await h.waitState(() => window.arenaReview.card_rules, null, 'wide Rules');
      const rules = (await h.state()).text_rects.map(([s]) => s).join(' ');
      assert.match(rules, /Missile 3 to attacker/);
      assert.match(rules, /Shield 3 to that ally/);
      const rows = (await h.state()).text_rects;
      const left = prefix => rows.find(([text]) => text.startsWith(prefix))[1];
      assert.ok(left('→ Shield') > left('together:'));
      for (const prefix of ['Missile on hit', 'Shield on block', 'Thorns on hit'])
        assert.equal(left(prefix), left('together:'), prefix + ' belongs outside the preceding group');
      await h.check('wide-rules');
      await h.shot('wide-rules');
    }
    await h.press('close-inspect');
    await h.waitState(() => window.arenaReview.scale_wells.length === 3, null, 'return to wells');
  }
  await h.open('houses', 'Scale');
  for (const cols of [3, 5]) {
    if (cols === 5) await h.press('scale-5');
    await h.check('houses-' + cols);
    const labels = (await h.state()).text_rects.map(([s]) => s);
    for (const label of ['Curse 2', 'Bomb 4', 'Missile 3', 'Heal 1'])
      assert.ok(labels.includes(label), 'missing ' + label);
    await h.shot('houses-' + cols);
    if (cols === 5) {
      await h.press('inspect-well-66');
      await h.waitState(() => window.arenaReview.controls.some(([k]) => k === 'inspect-heal'),
        null, 'open House example');
      await h.press('inspect-heal');
      await h.waitState(() => window.arenaReview.card_key === 'heal', null, 'read blast target');
      await h.check('houses-wide-inspect');
      await h.shot('houses-wide-inspect');
      await h.press('close-inspect');
    }
  }
};
