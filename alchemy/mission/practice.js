// The game and the practice board share combat rules, never a Run.
// This file is inlined after the wasm module loads in the two rehearsal pages.
function installPractice(mod, game, iconMasks, hold, persist) {
  const stage = document.getElementById('stage');
  const dialog = document.createElement('dialog');
  dialog.id = 'practice';
  dialog.setAttribute('aria-label', 'Arena help and challenges');
  dialog.innerHTML = '<svg viewBox="0 0 960 540" xmlns="http://www.w3.org/2000/svg"></svg>';
  const svg = dialog.querySelector('svg');
  const openButton = document.createElement('button');
  openButton.id = 'practice-open';
  openButton.textContent = '?';
  openButton.setAttribute('aria-label', 'Help and challenges');
  openButton.setAttribute('aria-haspopup', 'dialog');
  stage.style.position = 'relative';
  stage.append(openButton);
  document.body.append(dialog);

  // The earlier roster listens for gestures on window. Leave its event queue
  // intact and keep the underlying canvas alive while the clock is paused.
  for (const name of ['pointerdown', 'pointermove', 'pointerup', 'pointercancel']) {
    for (const node of [dialog, openButton]) node.addEventListener(name, (e) => e.stopPropagation());
  }
  // Repainting a focused SVG control can move focus to the document. Stop
  // shortcuts there too, before they can queue a shop action on window.
  document.addEventListener('keydown', (e) => {
    if (e.code === 'KeyM') return;
    if (dialog.open || dialog.contains(e.target) || (e.target === openButton && e.code === 'Space'))
      e.stopPropagation();
  });
  const keys = globalThis.gameKeys, hand = globalThis.gameHand;
  globalThis.gameKeys = () => (dialog.open ? '' : keys());
  globalThis.gameHand = () => (dialog.open ? new Float32Array() : hand());
  let snapshot, frozenTime, request;
  const time = globalThis.gameTime,
    asked = globalThis.gameAsked,
    report = globalThis.gameState;
  globalThis.gameTime = () => (dialog.open ? frozenTime : time());
  globalThis.gameAsked = () => request !== undefined || asked();
  globalThis.gameState = (json) => {
    report(json);
    if (request !== undefined) {
      const next = request;
      request = undefined;
      const frame = JSON.parse(json);
      // Wait until Rust has returned before invoking any other wasm function.
      queueMicrotask(() => show(frame, next));
    }
  };
  function sizeDialog() {
    const r = stage.getBoundingClientRect();
    const overBoard = screen === 'help';
    const width = overBoard ? r.width : Math.min(innerWidth, (innerHeight * 16) / 9);
    const height = (width * 9) / 16;
    Object.assign(dialog.style, {
      width: width + 'px',
      height: height + 'px',
      left: (overBoard ? r.left : (innerWidth - width) / 2) + 'px',
      top: (overBoard ? r.top : (innerHeight - height) / 2) + 'px',
    });
  }
  new ResizeObserver(() => {
    if (dialog.open) sizeDialog();
  }).observe(stage);
  addEventListener('resize', () => {
    if (dialog.open) sizeDialog();
  });
  function board() {
    dialog.close();
  }
  dialog.onclose = () => {
    if (!dialog.open) {
      drag = null;
      snapshot = null;
      svg.replaceChildren();
    }
  };
  function show(frame, toList) {
    if (!frame || stage.inert || frame.held || game.last[2] === 1 || document.querySelector('dialog[open]'))
      return;
    snapshot = frame;
    frozenTime = time();
    drag = null;
    dialog.showModal();
    if (toList && canPractice()) list();
    else help(frame.fighting ? 0 : frame.units.some((u) => u.home === 'Row(1)') ? 2 : 0);
  }
  function openHelp(toList) {
    if (!game.frames || stage.inert || game.last[2] === 1) return;
    if (hold) show(game.state(), toList);
    else request = toList;
  }
  openButton.onclick = () => openHelp(false);
  const menu = document.querySelector('#corners #menu');
  if (menu) {
    const button = document.createElement('button');
    button.textContent = 'Challenges';
    button.onclick = () => {
      menu.closest('dialog').close();
      openHelp(true);
    };
    menu.prepend(button);
  }

  function canPractice() {
    return !snapshot.fighting && !snapshot.fight && !snapshot.merge && !snapshot.open && !snapshot.over;
  }
  // Coordinates from the renderer are always in the 1280 by 720 game space.
  // Never look at the tower or predict the next opposing team.
  function reminder(index) {
    const { units, legal, gold: coins } = snapshot;
    const row = (i) => units.find((u) => u.home === 'Row(' + i + ')');
    const offer = (i) => units.find((u) => u.home === 'Offer(' + i + ')');
    const team = units.filter((u) => u.home.startsWith('Row('));
    const find = (key) => legal.map((a) => a[key]).find((a) => a && a.into < 100);
    const front = row(0);
    const name = (u) => u.data.looks[0].replaceAll('_', ' ').slice(0, 16);
    const tileAt = (u, node) => u.tiles.find((t) => t.key === String(node.key))?.at;
    const target = (a, b, u, node, other) => [a, b, node ? tileAt(u, node) : u?.at, node ? 23 : 46, other];
    switch (index) {
      case 0: {
        const buy = legal.find((a) => a.Buy)?.Buy;
        const u = buy && offer(buy.offer);
        if (!u)
          return [
            coins < 3 ? 'Buying costs 3 gold.' : 'No open purchase right now.',
            'Drag an offer onto your side when you can buy.',
          ];
        return target(
          'Drag this offer to your side for 3 gold.',
          'Even its ability moves the whole unit.',
          u,
        );
      }
      case 1:
        return target(
          front ? name(front) + ' is in front.' : 'The front faces the fight button.',
          team.length > 1
            ? 'Slide a portrait along the ground to reorder.'
            : 'Buy two units to change their order.',
          front,
        );
      case 2: {
        const u =
          team.find(
            (u) =>
              u.data.trigger === 'start' && u.data.nodes.some((n) => n.ability === 'shield' && n.parent < 0),
          ) || front;
        if (!u) return ['Buy a unit to move its ability.', 'In the shop an offer moves as a whole.'];
        const tile = u.data.nodes.find((n) => n.ability === 'shield' && n.parent < 0) || u.data.nodes[0];
        let line = 'The side of a tile sets its target.',
          other;
        if (u.data.trigger === 'start' && tile.parent < 0 && tile.ability === 'shield') {
          if (tile.dir === 'U') line = name(u) + ' gives itself ' + tile.level + ' Shield.';
          if (tile.dir === 'R') line = 'Shield targets a random enemy.';
          if (tile.dir === 'L') {
            const allies = team.filter((v) => v !== u);
            line =
              allies.length === 0
                ? 'No other ally. This branch stops.'
                : allies.length === 1
                  ? 'Only ' + name(allies[0]) + ' can receive Shield.'
                  : 'One other ally gets Shield at random.';
            if (allies.length === 1) other = allies[0].at;
          }
        }
        return target(line, 'Drag the tile around its flag to change targets.', u, tile, other);
      }
      case 3: {
        const move = find('BuyAndStack') || find('Stack');
        const src = move && (move.offer != null ? offer(move.offer) : row(move.from)),
          dst = move && row(move.into);
        if (!src || !dst)
          return [
            'Stack matching abilities to raise a level.',
            'Use a single ability copy. Shop stacks cost 2.',
          ];
        const tile = src.data.nodes[0],
          base = dst.data.nodes.find((n) => n.ability === tile.ability);
        return target(
          'Stacking adds ' + tile.level + ' to the matching level.',
          'Drop on the matching tile. Base stats stay.',
          src,
          tile,
          tileAt(dst, base),
        );
      }
      case 4: {
        const move = find('Fuse'),
          src = move && row(move.from),
          dst = move && row(move.into);
        if (!src || !dst)
          return ['Both units must fight before fusion.', 'Use different colours, up to three abilities.'];
        return target(
          'Both fought. Their colours differ.',
          'Drag this portrait onto the other unit’s tiles.',
          src,
          null,
          dst.sky,
        );
      }
      case 5: {
        const u = team.find((u) => u.data.nodes.some((n) => n.parent >= 0));
        if (!u)
          return ['Each ability adds its level to the number.', 'No chain here yet. Try one in Challenges.'];
        const child = u.data.nodes.find((n) => n.parent >= 0);
        return target(
          'Each ability passes its number forward.',
          'Move a tile earlier to raise a later effect.',
          u,
          child,
          tileAt(u, u.data.nodes[child.parent]),
        );
      }
    }
  }
  function help(i) {
    screen = 'help';
    topic = i;
    const fight = snapshot.fighting,
      done = snapshot.done;
    const [line, detail, at, r, other] = fight
      ? done
        ? ['Tap the graph to inspect that moment.', 'White numbers show what changed.', [630, 145], 24]
        : ['The timeline shows the fight so far.', 'Tap a point to watch from there.', [620, 696], 12]
      : snapshot.merge || snapshot.open
        ? ['Finish the fusion preview first.', 'Keep both abilities and one trigger.']
        : snapshot.over
          ? ['This run has ended.', 'Start a new run to practise in the shop.']
          : reminder(i);
    const top = at && at[1] < 296 ? 361 : 87;
    let s =
      box(0, 0, 960, 540, '#00061138', 'none', 0) +
      box(0, 0, 960, 76, '#03060aee', 'none', 0) +
      txt(31, 49, 'Help', 26, white, 'start') +
      btn('board', 802, 14, 130, 'Close') +
      box(64, top, 832, 102, '#090e19fc', edge) +
      txt(85, top + 39, line, Math.min(20, 990 / line.length), white, 'start') +
      txt(85, top + 73, detail, 17, dim, 'start');
    if (canPractice()) {
      s +=
        btn('list', 577, 14, 211, 'Challenges ' + won.size + '/6') +
        btn('try' + i, 720, top + 25, 150, 'Practice', true);
      rows.forEach(([label], j) => (s += btn('help' + j, 16 + j * 156, 470, 149, label, j === i, 54)));
    }
    if (at) {
      const x = at[0] * 0.75,
        y = at[1] * 0.75,
        sign = x < 480 ? 1 : -1;
      const side = r > 35 ? sign : 0;
      const start = Math.min(833, Math.max(127, x + side * 90));
      const above = y > top;
      const endX = x + side * (r + 8) * 0.7,
        endY = y + (above ? -1 : 1) * (r + 8) * (side ? 0.72 : 1);
      const d =
        'M' +
        start +
        ' ' +
        (above ? top + 102 : top) +
        ' Q' +
        start +
        ' ' +
        (endY + (above ? -35 : 35)) +
        ' ' +
        endX +
        ' ' +
        endY;
      s += cir(x, y, r + 3, gold, 'none', 2) + path(d, gold, 2.6, 'marker-end="url(#arrow)"');
      if (other) s += cir(other[0] * 0.75, other[1] * 0.75, i === 2 ? 47 : 25, teal);
    }
    paint(s);
  }

  // Completion is device-local. Separate keys let two tabs solve different
  // puzzles. A seeded run, a replay fixture or a sandbox never needs storage.
  const key = (i) => 'arena-practice-v1-' + rows[i][0];
  function testMove() {
    const edit =
      mode === 1
        ? ['buy', 'swap', 'ally', 'stack', fusionBase === 'f' ? 'flint' : 'pearl', chainEdit][n]
        : 'none';
    sel = '';
    try {
      card = JSON.parse(mod.practice(rows[n][0], edit));
    } catch {
      feedback = 'Could not test this board. Reset and try again.';
      draw();
      return;
    }
    if (card.passed) {
      won.add(n);
      try {
        if (persist) localStorage.setItem(key(n), '1');
      } catch {}
    }
    result = true;
    draw();
  }
  const white = '#edf3ff',
    dim = '#a1b3d0',
    teal = '#62e5ea',
    gold = '#ffc947',
    pink = '#f28db1',
    red = '#ff5a64',
    amber = '#ff9b59',
    violet = '#cb9af9',
    ink = '#090d17',
    edge = '#39435b',
    won = new Set();
  const icons = {};
  for (const [k, base64] of Object.entries(iconMasks)) {
    const c = document.createElement('canvas'),
      g = c.getContext('2d');
    c.width = c.height = 128;
    let p = g.createImageData(128, 128),
      data = atob(base64),
      col = k == 's' ? [244, 144, 177] : k == 'f' ? [254, 151, 87] : [103, 228, 234];
    for (let i = 0; i < 16384; i++) p.data.set([...col, data.charCodeAt(i)], i * 4);
    g.putImageData(p, 0, 0);
    icons[k] = c.toDataURL();
  }
  const rows = [
    ['Buy', 'Bring Pearl onto your team.', 'Drag an offer to your side. Even its tile moves the whole unit.'],
    [
      'Formation',
      'Put Pearl in front of Flint.',
      'Slide a portrait along the ground. The front is nearest the fight button.',
    ],
    [
      'Targeting',
      'Give Flint 4 Shield at battle start.',
      'Drag Pearl’s Shield to Ally, left of the flag. Flint is the only ally.',
    ],
    [
      'Stacking',
      'Give Pearl 8 Shield at battle start.',
      'Drag the shop copy onto Pearl’s ability. A stack raises only its level.',
    ],
    [
      'Fusion',
      'Make one unit with both abilities.',
      'Both fought. Drag Flint onto Pearl’s tiles, then confirm.',
    ],
    [
      'Chains',
      'Give one unit 6 Shield at battle start.',
      'Drag Strength between the flag and Shield. The chain starts at zero.',
    ],
  ];
  let screen = 'list',
    n = 0,
    mode = 0,
    hint = false,
    sel = '',
    feedback = '',
    result = false,
    drag = null,
    topic = 0,
    linkBack = false;
  const txt = (x, y, t, size = 19, c = white, al = 'middle', extra = '') =>
    `<text x="${x}" y="${y}" fill="${c}" font-size="${size}" text-anchor="${al}" ${extra}>${String(t).replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;')}</text>`;
  const box = (x, y, w, h, fill = ink, stroke = edge, r = 10, sw = 1.5) =>
    `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" fill="${fill}" stroke="${stroke}" stroke-width="${sw}"/>`;
  const cir = (x, y, r, s, fill = 'none', w = 1.6) =>
    `<circle cx="${x}" cy="${y}" r="${r}" fill="${fill}" stroke="${s}" stroke-width="${w}"/>`;
  const path = (d, c = dim, w = 2, props = '') =>
    `<path d="${d}" stroke="${c}" fill="none" stroke-width="${w}" stroke-linejoin="round" stroke-linecap="round" ${props}/>`;
  const grp = (a, html, label, prop = 'a') =>
    `<g role="button" aria-label="${label}" tabindex="0" data-${prop}="${a}">${html}</g>`;
  const btn = (a, x, y, w, t, accent = false, h = 50) =>
    grp(
      a,
      box(x, y, w, h, accent ? '#2b2110' : ink, accent ? gold : edge, 10, accent ? 2 : 1.5) +
        txt(x + w / 2, y + h / 2 + 6, t, 18, accent ? gold : white),
      t,
    );
  const icon = (k, x, y, s = 28) =>
    `<image href="${icons[k]}" x="${x - s / 2}" y="${y - s / 2}" width="${s}" height="${s}"/>`;
  const frame = `<defs>
<pattern id="stars" width="38" height="38" patternUnits="userSpaceOnUse"><circle cx="3" cy="3" r="1" fill="#485e84"/><circle cx="22" cy="22" r=".8" fill="#435372"/><circle cx="22" cy="3" r=".65" fill="#314565"/><circle cx="3" cy="22" r=".6" fill="#314565"/></pattern>
<radialGradient id="space"><stop stop-color="#09232b"/><stop offset="1" stop-color="#010307"/></radialGradient>
<radialGradient id="core"><stop stop-color="#ffe3ec"/><stop offset=".27" stop-color="#f781ad"/><stop offset="1" stop-color="#7e2455"/></radialGradient>
<radialGradient id="hot"><stop stop-color="#ffe8ad"/><stop offset=".4" stop-color="#fc974b"/><stop offset="1" stop-color="#a2370b"/></radialGradient>
<filter id="halo" x="-60%" y="-60%" width="220%" height="220%"><feGaussianBlur stdDeviation="3" result="b"/><feMerge><feMergeNode in="b"/><feMergeNode in="SourceGraphic"/></feMerge></filter>
<marker id="arrow" markerWidth="7" markerHeight="7" refX="5" refY="3" orient="auto"><path d="M0 0 L6 3 L0 6 L1.6 3 Z" fill="${gold}"/></marker><marker id="rose" markerWidth="7" markerHeight="7" refX="5" refY="3" orient="auto"><path d="M0 0 L6 3 L0 6 L1.6 3 Z" fill="#f28db1"/></marker></defs>`;
  const bg =
    box(0, 0, 960, 540, '#020509', 'none', 0) +
    `<ellipse cx="300" cy="330" rx="480" ry="350" fill="url(#space)"/>` +
    box(0, 0, 960, 540, 'url(#stars)', 'none', 0);
  const ground =
    box(0, 404, 960, 136, '#020609', 'none', 0) +
    Array.from({ length: 25 }, (_, i) =>
      path(`M${480 + (i - 12) * 43} 404 L${480 + (i - 12) * 95} 540`, '#0e1926', 1),
    ).join('') +
    [404, 419, 447, 490].map((y) => path('M0 ' + y + 'H960', y == 404 ? '#2e405b' : '#0e1926', 1)).join('');
  const check = (x, y, c) => path(`M${x - 8} ${y} l6 6 12 -14`, c, 3);
  function paint(content) {
    svg.innerHTML = frame + content;
    sizeDialog();
  }
  function symbol(i, x, y) {
    let s = [
      cir(0, 0, 14, gold) + cir(0, 0, 9, '#846229') + path('M0 -5V5M-5 0H5', gold),
      path('M-16 -6H15L9 -12M15 6H-16L-10 12', teal, 2.4),
      icon('s', 0, 0, 30),
      box(-14, -10, 21, 24, 'none', pink, 4) + box(-6, -16, 21, 24, ink, pink, 4) + txt(4, 2, '+', 19, pink),
      cir(-6, 0, 11, pink) + cir(6, 0, 11, amber),
      path('M-12 8L0 -8L13 7', dim) +
        cir(-12, 8, 5, teal, ink) +
        cir(0, -8, 5, amber, ink) +
        cir(13, 7, 5, pink, ink),
    ][i];
    return `<g transform="translate(${x} ${y})">${s}</g>`;
  }
  function list() {
    screen = 'list';
    let out =
      bg +
      box(0, 0, 960, 540, '#00040b73', 'none', 0) +
      txt(61, 56, 'Challenges', 32, white, 'start') +
      txt(314, 55, won.size + ' / 6', 20, teal, 'start') +
      btn('board', 716, 20, 184, '‹  My shop') +
      txt(61, 87, 'Practice in any order. Your run stays unchanged.', 17, dim, 'start');
    rows.forEach(([name, goal], i) => {
      let y = 106 + 69 * i,
        ok = won.has(i);
      out += grp(
        'go' + i,
        box(57, y, 846, 61, ok ? '#092024ed' : '#090f1bea', ok ? '#227079' : '#2a384e', 9) +
          txt(89, y + 37, '0' + (i + 1), 17, dim) +
          symbol(i, 137, y + 30) +
          txt(176, y + 38, name, 21, white, 'start') +
          txt(337, y + 37, goal, 17, dim, 'start') +
          cir(864, y + 30, 14, ok ? teal : '#576883', ok ? '#073539' : 'none') +
          (ok ? check(864, y + 30, teal) : ''),
        name,
      );
    });
    paint(out);
  }
  function gem(type, x, y, shop = false, size = 49) {
    let a = shop ? '#be9c34' : teal,
      pearl = type != 'f',
      flint = type != 's';
    let s = cir(0, 0, 49, a, '#04070d', 2.2) + cir(0, 0, 45, pearl ? '#8f345f' : '#a44a27', '#0d0a14', 1.3);
    if (flint)
      s += `<g filter="url(#halo)"><path d="M0 -33L26 -4L14 17L0 31L-26 0Z" fill="#6c200c" stroke="#fc7337"/><path d="M0 -33L9 -8L0 31L-9 2Z" fill="url(#hot)"/><path d="M-26 0L9 -8L26 -4L0 11Z" fill="#ffa86088"/></g>`;
    if (pearl) {
      for (let j of [25, -32, 90])
        s += `<ellipse rx="34" ry="15" stroke="#ff78b1" stroke-width="1.25" transform="rotate(${j})" fill="none"/>`;
      s += `<g filter="url(#halo)">${cir(0, 0, 12, '#ffb3cb', 'url(#core)')}${cir(22, 16, 3, pink, white)}${cir(-14, -21, 2.4, pink, white)}</g>`;
    }
    return `<g transform="translate(${x} ${y}) scale(${size / 49})">${s}</g>`;
  }
  const names = { f: 'Flint', s: 'Pearl', b: 'Pearl + Flint' },
    stats = { f: [3, 4], s: [1, 8], b: [4, 12] };
  const pick = (id, label, h) => grp(id, h, label, 'p');
  function tile(k, x, y, level, selected = false) {
    let c = k == 's' ? pink : k == 'f' ? amber : teal;
    return (
      (k === 't'
        ? cir(x, y, 24, '#239299', ink)
        : box(x - 24, y - 24, 48, 48, '#150f1a', selected ? gold : c, 10, selected ? 3 : 1.6)) +
      icon(k, x, y, 29) +
      (level ? box(x + 7, y + 9, 29, 19, ink, c, 5, 1) + txt(x + 21, y + 24, '+' + level, 15, c) : '')
    );
  }
  function unit(k, x, shop = false, stacked = false) {
    let y = 346,
      base = k == 'b',
      id = shop ? 'offer' : k,
      [p, h] = stats[k],
      sk = n === 2 && k == 's' && mode,
      first = base ? ((n === 5 && mode) || (n === 4 && fusionBase === 'f') ? 'f' : 's') : k;
    let s = path(`M${x} 301V${base ? 105 : sk ? 247 : 178}`, '#425867', 3);
    if (sk) s += path(`M${x} 247h-72`, pink, 3);
    s +=
      (shop ? pick('offer', 'Buy offer', tile('t', x, 247)) : tile('t', x, 247)) +
      pick(id, names[k], (sel === id ? cir(x, y, 54, gold) : '') + gem(k, x, y, shop));
    s += txt(x, 422, names[k], 18, white) + txt(x - 19, 448, p, 19, gold) + txt(x + 19, 448, h, 19, red);
    if (n === 4 && !base) s += cir(x + 31, y - 33, 8, teal, ink) + cir(x + 40, y - 33, 8, teal);
    let tx = sk ? x - 72 : x,
      ty = sk ? 247 : 177;
    function node(a, yy, xx) {
      const key = shop
        ? 'offer'
        : n === 2 && a === 's'
          ? 'shield'
          : n === 5
            ? a === 'f'
              ? 'strength'
              : 'shield'
            : id + 'tile';
      return pick(
        key,
        a === 's' ? 'Shield' : 'Strength',
        tile(a, xx, yy, a === 's' ? (stacked ? 8 : 4) : 2, sel === key),
      );
    }
    s += node(first, ty, tx);
    if (base) s += node(first === 's' ? 'f' : 's', 107, x);
    return s;
  }
  function start(i, back = false) {
    linkBack = back;
    screen = 'puzzle';
    n = i;
    reset();
  }
  function reset() {
    chainEdit = 'none';
    card = null;
    fusionBase = 's';
    mode = 0;
    feedback = '';
    hint = false;
    sel = '';
    result = false;
    draw();
  }
  function goal(x, y, t, w = 116) {
    return pick(
      t === 'Self' ? 'self' : t === 'Ally' ? 'ally' : 'dest',
      t,
      box(x - w / 2, y - 26, w, 52, '#1c1a14', gold, 12, 2) + txt(x, y + 6, t, 17, gold),
    );
  }
  function draw() {
    let s =
      bg +
      ground +
      box(0, 0, 960, 72, '#060912ed', '#253049', 0, 1) +
      btn('back', 15, 11, 102, '‹ Back') +
      txt(139, 44, rows[n][1], 20, white, 'start') +
      btn('hint', 712, 11, 106, hint ? 'Hide' : 'Hint', hint) +
      btn('reset', 832, 11, 111, 'Reset');
    let ready = mode === 1,
      merge = mode === 2;
    if (n === 0 || n === 3) {
      s += txt(182, 140, 'TEAM', 16, teal) + txt(780, 140, 'SHOP', 16, gold);
      if (n === 3 || ready) s += unit('s', 230, false, n === 3 && ready);
      else
        s += sel
          ? goal(230, 345, 'Team')
          : cir(230, 345, 50, '#395569', '#061317') + txt(230, 353, '+', 28, teal);
      if (!ready) s += unit('s', 744, true);
      else s += cir(744, 345, 48, '#3b3c3a');
      s += txt(480, 382, ready ? '0 gold' : n === 0 ? '3 gold' : '2 gold', 18, gold);
      if (n === 3 && sel === 'offer') s += goal(230, 205, 'Stack');
    } else if (n === 1) {
      s +=
        unit(ready ? 's' : 'f', 412) +
        unit(ready ? 'f' : 's', 216) +
        txt(506, 354, '▶', 31, teal) +
        txt(412, 119, 'FRONT', 16, teal);
      if (sel) s += goal((sel === 's') !== ready ? 412 : 216, 344, 'Move');
    } else if (n === 2) {
      s += unit('s', 222) + unit('f', 436);
      if (sel === 'shield') s += goal(150, 247, 'Ally', 90) + goal(222, 180, 'Self', 90);
      if (ready) s += cir(436, 346, 54, pink) + txt(435, 121, 'Only ally', 16, teal);
    } else if (n === 4 && !mode) {
      s += unit('f', 209) + unit('s', 430);
      if (sel === 'f' || sel === 's') s += goal(sel === 'f' ? 430 : 209, 206, 'Fuse');
    } else {
      s += unit('b', 308);
      if (n === 5 && sel) {
        if ((sel === 'strength') !== ready) s += goal(308, 212, 'Insert', 106);
        else s += goal(308, 105, 'Last', 98);
      }
      if (n === 5)
        s +=
          txt(375, 115, ready ? 'Shield +4' : 'Strength +2', 17, ready ? pink : amber, 'start') +
          txt(375, 183, ready ? 'Strength +2' : 'Shield +4', 17, ready ? amber : pink, 'start') +
          txt(375, 253, 'Battle Start', 17, teal, 'start');
    }
    const side = !(n === 0 || n === 3);
    let extra = [
      ['Pearl costs 3 gold.', 'An offer moves as a unit.'],
      ['The front unit takes', 'the first hit.'],
      ['Pearl has Shield +4.', 'Flint is the only ally.'],
      ['Matching ability', 'Only its level rises.'],
      ['Both have fought once.', 'Two different colours.'],
      ['The flag starts at 0.', 'Read from the bottom.'],
    ][n];
    if (n === 4 && mode) extra = ['One Battle Start trigger.', 'Two different abilities.'];
    if (side) {
      s +=
        box(588, 140, 342, 216, '#090e19ed', edge, 14) +
        txt(613, 177, '0' + (n + 1) + '   ' + rows[n][0], 20, teal, 'start') +
        path('M613 195H901', edge, 1);
      if (n === 5) {
        let arr = ready
          ? [
              ['Strength', 2, 2, amber],
              ['Shield', 4, 6, pink],
            ]
          : [
              ['Shield', 4, 4, pink],
              ['Strength', 2, 6, amber],
            ];
        s += txt(613, 224, 'Battle Start', 17, dim, 'start') + txt(898, 224, '0', 18, white, 'end');
        arr.forEach(
          ([a, l, v, c], i) =>
            (s +=
              txt(613, 264 + i * 40, a, 18, c, 'start') +
              txt(899, 264 + i * 40, `${v - l} + ${l} = ${v}`, 18, c, 'end')),
        );
      } else
        s +=
          txt(613, 232, extra[0], 18, white, 'start') +
          txt(613, 260, extra[1], 18, white, 'start') +
          txt(
            613,
            318,
            merge ? 'Review before sealing' : ready ? 'Ready to test' : 'Practice only',
            17,
            merge ? gold : dim,
            'start',
          );
    }
    let msg =
      feedback ||
      (hint
        ? rows[n][2]
        : sel
          ? 'Choose where to drop it.'
          : n === 5
            ? 'Read upward from the flag. Move a tile to change the order.'
            : n === 4
              ? 'The linked rings show who has fought.'
              : n === 2
                ? 'The flag fires at battle start.'
                : n === 3
                  ? 'Pearl has Shield +4. A matching stack costs 2 gold.'
                  : n === 1
                    ? 'Your team faces right.'
                    : 'Choose an offer on the right.');
    if (ready && n === 0) msg = 'Pearl joined your team. Test the result.';
    if (ready && n === 3) msg = 'Pearl now has Shield +8. Test the result.';
    if (merge) {
      s += btn('cancel', 611, 474, 144, 'Cancel') + btn('seal', 771, 474, 166, 'Confirm', true);
      msg = 'Keep both abilities and one trigger.';
    } else s += btn('test', 770, 474, 165, 'Test  ▶', true);
    s += txt(
      26,
      505,
      msg,
      Math.min(18, Math.floor((merge ? 560 : 723) / (0.61 * msg.length))),
      feedback ? gold : hint ? teal : white,
      'start',
    );
    if (result) s = '<g inert pointer-events=\"none\">' + s + '</g>' + outcome(card.passed);
    paint(s);
  }
  function replay() {
    const ok = card.passed,
      front = card.first_hit === 'Pearl',
      dual = n === 1 || n === 2 || (n === 4 && !ok);
    const alone = n === 5 || (n === 4 && ok) ? 'b' : 's',
      hasTarget = card.recipient === 'Flint';
    const { shield, power: boost } = card;
    const scene =
      bg +
      ground +
      txt(480, 53, n === 1 ? 'First strike' : 'Battle Start', 29) +
      txt(480, 91, 'Practice replay   /   ' + rows[n][0], 17, dim);
    const ally = (type, x, gain) =>
      gem(type, x, 336, false, 53) +
      txt(x, 427, names[type], 19) +
      (gain ? icon('s', x - 24, 241, 33) + txt(x + 16, 248, '+' + shield, 24, pink) : '') +
      (type !== 's' ? icon('f', x - 24, 195, 32) + txt(x + 16, 202, '+' + boost, 24, amber) : '');
    const right = dual ? (front ? 's' : 'f') : alone;
    const side = dual ? ally(front ? 'f' : 's', 190, front ? hasTarget : !hasTarget) : '';
    let foe =
      cir(734, 336, 53, violet, '#0c0919', 2) +
      cir(734, 336, 48, '#6b5491') +
      txt(734, 427, 'Slate', 19, violet);
    for (let i = 0; i < 5; i++)
      foe += box(
        711 + i * 4,
        313 + i * 4,
        46 - i * 8,
        46 - i * 8,
        'none',
        i === 4 ? white : violet,
        3,
      ).replace('<rect', '<rect transform="rotate(' + (45 + i * 9) + ' 734 336)"');
    let line = [
      'Pearl starts with 4 Shield.',
      ok ? 'Pearl blocks Slate’s first hit.' : 'Slate hits Flint first.',
      ok ? 'Pearl gives Flint 4 Shield.' : 'Pearl shields herself.',
      ok ? 'Pearl starts with 8 Shield.' : 'Pearl starts with 4 Shield.',
      ok ? 'Both abilities fire on one unit.' : 'Each unit fires its own ability.',
      ok ? 'Strength passes 2 to Shield.' : 'Shield passes 4 to Strength.',
    ][n];
    const effect =
      n === 1
        ? path('M669 336H439', violet, 3) + txt(559, 311, '← 1 hit', 19, violet)
        : hasTarget
          ? path('M193 278Q270 227 357 277', pink, 2.5, 'marker-end="url(#rose)"')
          : '';
    paint(
      scene +
        side +
        ally(right, 366, !dual || hasTarget || front) +
        foe +
        effect +
        txt(34, 505, line, 20, white, 'start') +
        btn('recap', 737, 474, 192, 'Result', true),
    );
  }

  function outcome(ok) {
    let lines = [
      ['Pearl joined your team.', '3 gold spent  ·  1 unit'],
      ['Pearl took the first hit.', 'Flint stayed behind Pearl.'],
      ['Pearl  →  Flint  +4 Shield', 'Flint was Pearl’s only ally.'],
      ['Shield    4 + 4 = 8', 'Base stats stayed at 1 power and 8 HP.'],
      ['4 power  ·  12 HP', 'One trigger, both abilities.'],
      ['Strength    0 + 2 = 2', 'Shield      2 + 4 = 6'],
    ][n];
    if (!ok)
      lines = [
        ['The team is empty.', 'Pearl is still in the shop.'],
        ['Flint took the first hit.', 'Pearl is still behind Flint.'],
        ['Pearl  →  Pearl  +4 Shield', 'Flint received 0 Shield.'],
        ['Pearl gained 4 Shield.', 'The second copy is still in the shop.'],
        ['Two units, two triggers.', 'A preview needs confirmation.'],
        ['Shield      0 + 4 = 4', 'Strength    4 + 2 = 6'],
      ][n];
    let title = ok ? 'Challenge complete' : 'Try again';
    return `<g class="success">${box(0, 0, 960, 540, '#000512d9', 'none', 0)}${box(166, 82, 628, 374, '#080e19', ok ? '#397a82' : edge, 18, 2)}${txt(480, 132, '0' + (n + 1) + '  /  ' + rows[n][0].toUpperCase(), 17, dim)}${txt(480, 182, (ok ? '✓  ' : '') + title, 30, ok ? teal : white)}${txt(480, 241, lines[0], 22, n === 5 && !ok ? pink : white)}${txt(480, 279, lines[1], 20, n === 5 && ok ? pink : dim)}${txt(480, 329, n === 5 ? (ok ? 'Shield got the 2 carried forward by Strength.' : 'Shield fired before it could use Strength.') : ok ? 'Your check stays if you try again.' : 'Change your move and test again.', 17, dim)}${btn('list', 204, 373, 168, 'Challenges')}${btn(n === 0 && !ok ? 'reset' : 'replay', 386, 373, 143, n === 0 && !ok ? 'Reset' : 'Replay')}${btn(ok ? 'next' : 'again', 543, 373, 210, ok ? (n === 5 ? 'My shop' : 'Next challenge') : 'Edit board', true)}</g>`;
  }
  function select(a) {
    if (result || mode === 2) return;
    if (sel && (a === 'dest' || a !== sel)) {
      drop(sel, a);
      return;
    }
    if (sel === a) {
      sel = '';
      feedback = '';
      draw();
      return;
    }
    let allowed = [['offer'], ['s', 'f'], ['shield'], ['offer'], ['f', 's'], ['strength', 'shield']][n];
    if (!allowed.includes(a) || (mode === 1 && [0, 3, 4].includes(n))) {
      feedback =
        mode === 1
          ? 'Test the result or reset the puzzle.'
          : n === 2
            ? 'A portrait changes formation. Try the ability tile.'
            : n === 5
              ? 'Move the ability tiles above the flag.'
              : 'Try moving the whole unit.';
      sel = '';
    } else {
      sel = a;
      feedback = '';
    }
    draw();
  }
  function drop(a, b) {
    sel = '';
    feedback = '';
    if (
      b === 'dest' ||
      (n === 1 && ['s', 'f'].includes(b) && a !== b) ||
      (n === 3 && b === 'stile') ||
      (n === 4 && b === (a === 'f' ? 'stile' : 'ftile')) ||
      (n === 5 && ['strength', 'shield'].includes(b) && a !== b)
    ) {
      mode = n === 4 ? 2 : n === 5 || n === 1 ? 1 - mode : 1;

      if (n === 5) chainEdit = mode === 1 ? (a === 'strength' ? 'insert' : 'last') : 'none';
      if (n === 4) fusionBase = a === 'f' ? 's' : 'f';
    } else if (n === 2 && (b === 'self' || b === 'ally')) mode = Number(b === 'ally');
    else
      feedback =
        n === 3
          ? 'Stack on the Shield tile above Pearl’s portrait.'
          : 'That drop changes nothing. Try another spot.';
    draw();
  }
  let fusionBase = 's',
    chainEdit = 'none',
    card;
  function act(a) {
    if (a === 'replay') {
      screen = 'replay';
      replay();
    } else if (a === 'recap') {
      screen = 'puzzle';
      draw();
    } else if (a === 'list') list();
    else if (a === 'board') board();
    else if (a.startsWith('help')) help(+a.slice(4));
    else if (a.startsWith('try')) start(+a.slice(3), true);
    else if (a.startsWith('go')) start(+a.slice(2));
    else if (a === 'back') linkBack ? help(topic) : list();
    else if (a === 'reset' || a === 'cancel') reset();
    else if (a === 'seal') {
      mode = 1;
      feedback = 'Fusion confirmed. Test the result.';
      draw();
    } else if (a === 'hint') {
      hint = !hint;
      feedback = '';
      sel = '';
      draw();
    } else if (a === 'test') {
      testMove();
    } else if (a === 'again') {
      result = false;
      feedback = '';
      draw();
    } else if (a === 'next') {
      if (n === 5) board();
      else start(n + 1);
    }
  }
  function pos(e) {
    return new DOMPoint(e.clientX, e.clientY).matrixTransform(svg.getScreenCTM().inverse());
  }
  // Let the browser finish the click before closing the dialog. Closing on
  // pointerup sends a touch's synthesized click through to the Help button.
  svg.onclick = (e) => {
    const t = e.target.closest('[data-a]');
    if (
      !t ||
      (result && screen === 'puzzle' && !t.closest('.success')) ||
      (mode === 2 && screen === 'puzzle' && t.dataset.a === 'test')
    )
      return;
    act(t.dataset.a);
  };
  svg.onpointerdown = (e) => {
    if (!e.isPrimary || e.button !== 0 || drag) return;
    const t = e.target.closest('[data-p]');
    if (!t || result || mode === 2) return;
    let p = pos(e),
      id = t.dataset.p;
    svg.setPointerCapture(e.pointerId);
    drag = { p, id, prev: sel, moved: false };
    if (id && !sel) select(id);
  };
  svg.onpointermove = (e) => {
    if (!e.isPrimary || !drag || !drag.id || !sel || drag.prev) return;
    let p = pos(e);
    if (Math.hypot(p.x - drag.p.x, p.y - drag.p.y) < 7 && !drag.moved) return;
    drag.moved = true;
    svg.querySelector('#ghost')?.remove();
    svg.insertAdjacentHTML(
      'beforeend',
      `<g id="ghost" pointer-events="none" opacity=".82" transform="translate(${p.x} ${p.y})">${sel === 'shield' || sel === 'strength' ? tile(sel === 'shield' ? 's' : 'f', 0, 0, sel === 'shield' ? 4 : 2, true) : gem(sel === 'f' ? 'f' : 's', 0, 0, false, 39)}</g>`,
    );
  };
  svg.onpointerup = (e) => {
    if (!e.isPrimary || !drag) return;
    let d = drag;
    drag = null;
    svg.querySelector('#ghost')?.remove();
    if (d.prev) {
      select(d.id);
      return;
    }
    if (!d.moved || !sel) return;
    let p = pos(e),
      x = p.x,
      y = p.y,
      at = (a, b, r = 65) => Math.hypot(a - x, b - y) < r;
    let to = [
      x < 472 && y > 195 && y < 460,
      at((sel === 's') !== !!mode ? 412 : 216, 345, 92),
      at(150, 247, 53),
      at(230, 206, 93),
      at(sel === 'f' ? 430 : 209, 202, 85),
      at(308, (sel === 'strength') !== !!mode ? 212 : 105, 64),
    ][n];
    drop(sel, to ? 'dest' : n === 2 && at(222, 177, 47) ? 'self' : 'miss');
  };
  svg.onpointercancel = (e) => {
    if (!e.isPrimary) return;
    drag = null;
    if (screen === 'puzzle') {
      sel = '';
      draw();
    }
  };
  svg.onkeydown = (e) => {
    if (result && screen === 'puzzle' && !e.target.closest('.success')) return;
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      let t = e.target.closest('[data-a],[data-p]');
      if (t) t.dataset.a ? act(t.dataset.a) : select(t.dataset.p);
    }
  };
  if (persist)
    try {
      rows.forEach((_, i) => {
        if (localStorage.getItem(key(i)) === '1') won.add(i);
      });
    } catch {}
}
