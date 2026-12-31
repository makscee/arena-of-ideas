// Inlined by build-replay.mjs. Only the film receives a copy of these edits.
const $ = el;
const { abilities: a, triggers: t } = content;
const { icons, colors, portraits } = art;
const heroes = [...content.heroes].sort((a, b) => a.name.localeCompare(b.name));
const pretty = (s) => s.replaceAll('_', ' ');
const teamName = { a: 'Attackers', b: 'Defenders' };
let draft, side, index, u, mode, at, dir, origin, nextKey, historyStack;

// Keep stable handles while moving branches. Convert back to the engine's
// parent-before-child indices only when sending a fresh starting position.
function editable(unit) {
  return {
    ...unit,
    power: unit.p,
    nodes: unit.nodes.map((n, i) => ({
      id: i + 1,
      key: n.key,
      k: n.ability,
      n: n.level,
      p: n.parent + 1,
      d: n.dir,
      target: n.target,
      donor: n.donor ?? (i && !unit.edited ? unit.looks[i] : undefined),
    })),
  };
}
function copy(fight) {
  return { ...fight, a: fight.a.map(editable), b: fight.b.map(editable) };
}
function starting(unit) {
  const indices = new Map([[0, -1]]),
    nodes = [];
  const pending = [...unit.nodes];
  while (pending.length) {
    const i = pending.findIndex((n) => indices.has(n.p));
    if (i < 0) throw Error('Disconnected branch');
    const [n] = pending.splice(i, 1);
    const parent = indices.get(n.p);
    const source = parent < 0 ? t[unit.trigger] : a[nodes[parent].ability];
    indices.set(n.id, nodes.length);
    nodes.push({
      key: n.key,
      ability: n.k,
      level: n.n,
      parent,
      dir: n.d,
      donor: n.donor,
      target: n.target ?? (source.sides[n.d] ? undefined : 'same'),
    });
  }
  return {
    id: unit.id,
    p: unit.power,
    hp: unit.hp,
    trigger: unit.trigger,
    battles: unit.battles,
    looks: [unit.looks[0], ...nodes.flatMap((n) => (n.donor ? [n.donor] : []))],
    nodes,
    edited: true,
  };
}
function base(h) {
  const id = nextKey++;
  return editable({
    id,
    looks: [h.name],
    p: h.p,
    hp: h.hp,
    trigger: h.trigger,
    battles: 0,
    nodes: [{ key: id, ability: h.ability, level: h.level, parent: -1, dir: h.side }],
  });
}
function picture(root, unit) {
  for (const name of [unit.looks[0], ...unit.nodes.flatMap((n) => (n.donor ? [n.donor] : []))]) {
    const img = document.createElement('img');
    img.src = 'data:image/png;base64,' + portraits[name];
    img.alt = '';
    root.append(img);
  }
}
function selectTeam(key, i = -1) {
  side = key;
  index = i;
  u = draft[key][i];
}
function teams() {
  selectTeam('a');
  pick('teams', 0);
}
function save() {
  historyStack.push({ draft: structuredClone(draft), side, index, at });
}
function unitChange(fn) {
  save();
  fn();
  teams();
}
function lineup() {
  const root = $('lineups');
  root.replaceChildren();
  for (const key of ['a', 'b']) {
    const team = draft[key];
    const section = document.createElement('section');
    section.className = 'team';
    section.id = 'team-' + key;
    section.style.setProperty('--accent', key === 'a' ? 'var(--aqua)' : '#c59bff');
    root.append(section);
    const bar = document.createElement('div');
    bar.className = 'side';
    section.append(bar);
    const title = document.createElement('strong');
    title.textContent = teamName[key] + ' · ' + team.length;
    bar.append(title);
    btn(bar, '+ Unit', () => {
      selectTeam(key);
      pick('hero', 0);
    }).disabled = team.length >= content.team_size;
    btn(bar, 'Clear', () => unitChange(() => (draft[key] = []))).disabled = !team.length;
    btn(bar, 'Restore side', () => unitChange(() => (draft[key] = original[key].map(editable))));
    const row = document.createElement('div');
    row.className = 'members';
    section.append(row);
    team.forEach((unit, i) => {
      const box = document.createElement('article');
      row.append(box);
      const open = (m, id = 0) => {
        selectTeam(key, i);
        pick(m, id);
      };
      const label = pretty(unit.looks[0]);
      const edit = btn(box, '', () => open('unit'), 'portrait');
      edit.setAttribute('aria-label', label);
      picture(edit, unit);
      btn(box, i + 1 + ' · ' + label, () => open('unit'), 'hero');
      const stats = document.createElement('div');
      stats.className = 'stats';
      box.append(stats);
      for (const k of ['power', 'hp']) {
        const b = btn(stats, unit[k], () => open(k));
        b.setAttribute('aria-label', (k === 'hp' ? 'HP' : 'Power') + ' ' + unit[k]);
      }
      const parts = document.createElement('div');
      parts.className = 'parts';
      box.append(parts);
      for (const n of [null, ...unit.nodes]) {
        const b = btn(parts, '', () => open('inspect', n?.id ?? 0));
        b.setAttribute('aria-label', n ? a[n.k].name : t[unit.trigger].name);
        icon(b, n ? 'a' + n.k : 't' + unit.trigger, n ? colour(n.k) : '#4fe0c8');
      }
    });
    if (!team.length)
      btn(row, '+ Add first unit', () => {
        selectTeam(key);
        pick('hero', 0);
      });
  }
  btn(root, 'Fight versions', () => pick('versions', 0));
}
const target = {
  same: 'Same target',
  self: 'Self',
  enemy: 'Random enemy',
  ally: 'Random ally',
  source: 'Source',
  front: 'Front enemy',
};
const colour = (k) => '#' + colors[a[k].colour];
function icon(node, key, color) {
  const c = document.createElement('canvas');
  c.width = c.height = 128;
  const ctx = c.getContext('2d'),
    d = ctx.createImageData(128, 128);
  const mask = atob(icons[key]);
  for (let i = 0; i < mask.length; i++) d.data[4 * i + 3] = mask.charCodeAt(i);
  ctx.putImageData(d, 0, 0);
  ctx.globalCompositeOperation = 'source-in';
  ctx.fillStyle = color;
  ctx.fillRect(0, 0, 128, 128);
  node.prepend(c);
}
function btn(root, name, fn, cls = '') {
  const b = document.createElement('button');
  b.textContent = name;
  b.onclick = fn;
  b.className = cls;
  root.append(b);
  return b;
}
const dirs = { L: [-1, 0, '←', 'Left'], U: [0, -1, '↑', 'Up'], R: [1, 0, '→', 'Right'] };
const node = (id) => u?.nodes.find((n) => n.id === id);
const child = (p, d) => u.nodes.find((n) => n.p === p && n.d === d);
const item = (id) => (id ? a[node(id).k] : t[u.trigger]);
const name = (id) => item(id).name;
const glyph = (id) => (id ? 'a' + node(id).k : 't' + u.trigger);
const tint = (id) => (id ? colour(node(id).k) : '#4fe0c8');
const defaultFor = (p, d) => item(p).sides[d] || 'same';
const aim = (p, d) => child(p, d)?.target || defaultFor(p, d);
const branch = (id) => [id, ...u.nodes.filter((n) => n.p === id).flatMap((n) => branch(n.id))];
function layout(nodes = u.nodes) {
  const pos = new Map([[0, [0, 0]]]),
    cells = new Set(['0,0']);
  const stack = [0];
  while (stack.length) {
    const id = stack.pop(),
      [x, y] = pos.get(id);
    for (const n of nodes.filter((v) => v.p === id)) {
      const [dx, dy] = dirs[n.d],
        point = [x + dx, y + dy];
      if (cells.has(point.join())) return null;
      cells.add(point.join());
      pos.set(n.id, point);
      stack.push(n.id);
    }
  }
  return pos.size === nodes.length + 1 ? pos : null;
}
function swap(p, d) {
  const c = child(p, d),
    n = node(at);
  if (mode !== 'move' || !c || c.id === at || n.p !== p) return false;
  return !!layout(u.nodes.map((v) => (v.id === at ? { ...v, d } : v.id === c.id ? { ...v, d: n.d } : v)));
}
function test(p, d) {
  if (swap(p, d)) return true;
  if (mode === 'move') return layout(u.nodes.map((n) => (n.id === at ? { ...n, p, d } : n)));
  return u.nodes.length < 126 && layout([...u.nodes, { p, d, id: -1 }]);
}
function pick(m, id = at, d = 'U', p = id) {
  mode = m;
  at = id;
  dir = d;
  origin = p;
  $('search').value = '';
  draw();
}
function change(fn, id = at) {
  save();
  fn();
  u ? pick('inspect', id) : teams();
}
function move(id) {
  pick('move', id, node(id).d, node(id).p);
}
function connect(p, d) {
  const c = child(p, d);
  if (mode !== 'move') return c ? move(c.id) : pick('add', p, d);
  if (c?.id === at) return pick('inspect', at);
  if (swap(p, d))
    return change(() => {
      const n = node(at);
      c.d = n.d;
      n.d = d;
      delete c.target;
      delete n.target;
    });
  if (test(p, d))
    change(() => {
      const n = node(at);
      n.p = p;
      n.d = d;
      delete n.target;
    });
}
function board() {
  if (!u || !editor.open || !$('path').clientHeight) return;
  const path = $('path'),
    space = $('space'),
    pos = layout(),
    moving = mode === 'move',
    sel = moving ? origin : at;
  const members = moving ? branch(at) : [];
  const plus = Object.keys(dirs).filter(
    (d) => !child(sel, d) && test(sel, d) && (mode === 'inspect' || moving || (mode === 'add' && dir === d)),
  );
  const [cx, cy] = pos.get(sel);
  const points = [...pos.values(), ...plus.map((d) => [cx + dirs[d][0], cy + dirs[d][1]])];
  const xs = points.map((v) => v[0]),
    ys = points.map((v) => v[1]);
  const cols = Math.max(...xs) - Math.min(...xs) + 1,
    rows = 1 - Math.min(...ys);
  const w = path.clientWidth,
    h = path.clientHeight;
  const dx = Math.min(126, Math.max(100, Math.floor(w / 3))),
    tight = rows >= 4 || h < 306,
    dy = tight
      ? Math.max(82, Math.min(105, Math.floor((h - 94) / Math.max(2, rows - 1))))
      : Math.min(111, Math.floor((h - 108) / 2));
  space.classList.toggle('tight', tight);
  const sw = Math.max(w, (cols - 1) * dx + 100),
    sh = Math.max(h, (rows - 1) * dy + (tight ? 94 : 104));
  const ox = (sw - (cols - 1) * dx) / 2 - Math.min(...xs) * dx,
    oy = (sh + (rows - 1) * dy) / 2 - 8;
  space.replaceChildren();
  space.style.width = sw + 'px';
  space.style.height = sh + 'px';
  function put(el, x, y, label) {
    el.style.left = ox + x * dx + 'px';
    el.style.top = oy + y * dy + 'px';
    if (label) {
      el.setAttribute('aria-label', label);
      el.title = label;
    }
    return el;
  }
  function wire(p, d, n) {
    const [x, y] = pos.get(p),
      [vx, vy, arr, word] = dirs[d],
      on = moving ? n?.id === at : p === sel;
    const line = document.createElement('div');
    space.append(line);
    line.className = 'wire' + (!n ? ' empty' : on ? ' on' : '');
    line.style.width = (vy ? 2 : dx) + 'px';
    line.style.height = (vy ? dy : 2) + 'px';
    line.style.setProperty('--angle', vy ? '0deg' : '90deg');
    put(line, x + vx / 2, y + vy / 2);
    if (n) {
      const b = btn(
        space,
        '',
        () => (moving && !swap(p, d) ? move(n.id) : connect(p, d)),
        'arrow' + (on ? ' on' : ''),
      );
      b.innerHTML = '<i>' + arr + '</i>';
      put(
        b,
        x + vx / 2,
        y + vy / 2 + (vy ? (tight ? 10 : 12) / dy : 0),
        swap(p, d) ? 'Swap with ' + name(n.id) : 'Move ' + name(n.id) + ' · ' + word + ' · ' + target[aim(p, d)],
      );
    } else {
      put(
        btn(space, '+', () => connect(p, d), 'add'),
        x + vx,
        y + vy,
        (moving ? 'Move ' + name(at) : 'Add ability') + ' · ' + word + ' · ' + target[aim(p, d)],
      );
    }
  }
  for (const n of u.nodes) wire(n.p, n.d, n);
  for (const d of plus) wire(sel, d);
  for (const [id, [x, y]] of pos) {
    const n = node(id),
      lit = id === sel,
      part = members.includes(id);
    const open = () => (moving ? (part ? pick('inspect', id) : pick('move', at, dir, id)) : pick('inspect', id));
    const b = put(
      btn(space, '', open, 'star' + (id ? '' : ' root') + (lit ? ' lit' : '') + (part ? ' moving' : '')),
      x,
      y,
      name(id),
    );
    b.style.setProperty('--c', tint(id));
    icon(b, glyph(id), tint(id));
    if (id) {
      const lvl = put(
        btn(space, '', () => pick('level', id), 'level'),
        x + 21 / dx,
        y + 18 / dy,
        name(id) + ' level ' + n.n,
      );
      lvl.style.setProperty('--c', tint(id));
      lvl.innerHTML = '<b>+' + n.n + '</b>';
    }
    const label = put(
      btn(space, name(id), open, 'label' + (lit ? ' litname' : '') + (id ? '' : ' rootname')),
      x,
      y + (tight ? 32 : 39) / dy,
    );
    label.tabIndex = -1;
    label.setAttribute('aria-hidden', 'true');
  }
  {
    const px = ox + cx * dx,
      py = oy + cy * dy;
    if (sw > w) path.scrollLeft = px - w / 2;
    if (sh > h) path.scrollTop = py - h * 0.58;
  }
}

function draw() {
  const all = mode === 'teams';
  $('grid').className = all ? 'overview' : u ? '' : 'standalone';
  $('lineups').hidden = !all;
  $('options').hidden = all;
  $('teams').hidden = all;
  $('left').hidden = !u;
  $('undo').disabled = !historyStack.length;
  $('title').textContent = u ? pretty(u.looks[0]) : 'Sandbox · Floor ' + draft.floor;
  $('error').textContent = '';
  if (all) return lineup();
  if (u) {
    board();
    $('face').replaceChildren();
    picture($('face'), u);
    $('face').setAttribute('aria-label', pretty(u.looks[0]) + ' options');
    for (const k of ['power', 'hp']) {
      $(k).innerHTML = '<small>' + (k === 'hp' ? 'HP' : 'Power') + '</small>' + u[k];
      $(k).onclick = () => pick(k);
      $(k).classList.toggle('active', mode === k);
    }
  }
  $('choices').scrollTop = 0;
  const hero = mode === 'hero' || mode === 'fuse';
  $('search').hidden = !hero && !['add', 'ability', 'trigger'].includes(mode);
  $('search').placeholder = hero ? 'Find hero' : mode === 'trigger' ? 'Find trigger' : 'Find ability';
  $('search').setAttribute('aria-label', $('search').placeholder);
  options();
}
function options() {
  const list = $('choices'),
    title = $('heading');
  list.replaceChildren();
  title.replaceChildren();
  const q = $('search').value.trim().toLowerCase();
  const priority = (text) => {
    const value = pretty(text).toLowerCase();
    return value === q ? 0 : value.startsWith(q) ? 1 : value.includes(q) ? 2 : 3;
  };
  const matches = (dict) => Object.entries(dict).sort(([, x], [, y]) => priority(x.name) - priority(y.name));
  const n = node(at);
  function head(text, desc = '', id = null) {
    if (id !== null) icon(title, glyph(id), tint(id));
    const words = document.createElement('strong');
    words.textContent = text;
    title.append(words);
    if (desc) {
      const sub = document.createElement('small');
      sub.textContent = desc;
      words.append(sub);
    }
    if (mode !== 'inspect')
      btn(title, 'Back', () =>
        mode === 'target'
          ? move(at)
          : mode === 'fuse'
            ? pick('add', at, dir)
            : !u || mode === 'unit'
              ? teams()
              : pick('inspect', at),
      );
    else if (mode === 'inspect' && at) btn(title, '+' + n.n, () => pick('level'));
  }
  function option(text, desc, fn, k = '', selected = false, sign = '', end = '') {
    if (q && !(text + ' ' + desc).toLowerCase().includes(q)) return;
    const row = btn(list, '', fn, 'row' + (selected ? ' chosen' : ''));
    if (sign) {
      const mark = document.createElement('i');
      mark.textContent = sign;
      row.append(mark);
    }
    const words = document.createElement('span');
    words.textContent = text;
    row.append(words);
    if (desc) {
      const sub = document.createElement('small');
      sub.textContent = desc;
      words.append(sub);
    }
    if (k) icon(row, k, k[0] === 'a' ? colour(k.slice(1)) : '#4fe0c8');
    if (selected || end) {
      const trail = document.createElement('b');
      trail.textContent = selected ? '✓' : end;
      row.append(trail);
    }
    return row;
  }
  const act = (text, fn, sign) => option(text, '', fn, '', false, sign, '›').classList.add('end');
  const description = (x) => x.line.replaceAll('{}', 'target').replace(/^target/, 'Target');
  if (mode === 'inspect' || mode === 'move') {
    const moving = mode === 'move',
      p = moving ? origin : at,
      sub = moving ? branch(at).slice(1) : [];
    if (moving)
      head(
        'Move ' + name(at),
        sub.length
          ? 'With ' + sub.slice(0, 3).map(name).join(', ') + (sub.length > 3 ? ' …' : '')
          : 'Choose a new direction',
        at,
      );
    else head(name(at), description(item(at)), at);
    const hint = document.createElement('div');
    hint.className = 'hint';
    hint.textContent = moving ? 'From ' + name(p) + ' · tap a parent to change it' : 'Outgoing directions';
    list.append(hint);
    for (const [d, [, , arr, word]] of Object.entries(dirs)) {
      const c = child(p, d),
        same = moving && c?.id === at,
        blocked = (moving || !c) && !test(p, d);
      const incoming = moving && c?.id !== at;
      const custom = (!incoming && !!c?.target) || !item(p).sides[d],
        dest = target[incoming ? defaultFor(p, d) : aim(p, d)];
      const title = moving ? dest : c ? name(c.id) : blocked ? 'Blocked' : 'Add ability';
      const desc =
        !moving && !c && u.nodes.length >= 126
          ? 'Grid limit (126 abilities)'
          : moving
            ? word +
              ' · ' +
              (same
                ? 'Current'
                : swap(p, d)
                  ? 'Swap with ' + name(c.id)
                  : c
                    ? name(c.id) + ' here'
                    : blocked
                      ? 'Branch overlaps'
                      : 'Open')
            : dest;
      const row = option(
        title,
        desc + (custom ? ' · Custom' : ''),
        () => connect(p, d),
        '',
        same,
        arr,
        !c && !blocked ? '+' : !moving && c ? '›' : '',
      );
      row.disabled = blocked;
      if (!c && !blocked) row.classList.add('free');
    }
    if (moving) {
      option(
        'Change target',
        name(n.p) + ' ' + dirs[n.d][2] + ' ' + target[aim(n.p, n.d)],
        () => pick('target'),
        '',
        false,
        '◎',
        '›',
      );
    } else if (at) {
      act('Change ability', () => pick('ability'), '↻');
      act('Move branch', () => move(at), '↗');
      const earlier = u.nodes.slice(0, u.nodes.indexOf(n)).findLast((v) => v.p === n.p);
      if (earlier)
        act(
          'Fire before ' + name(earlier.id),
          () =>
            change(() => {
              u.nodes.splice(u.nodes.indexOf(n), 1);
              u.nodes.splice(u.nodes.indexOf(earlier), 0, n);
            }),
          '↑',
        );
      const size = branch(at).length;
      act(
        size === 1 ? 'Remove ability' : 'Remove branch (' + size + ')',
        () => {
          const ids = branch(at);
          change(() => (u.nodes = u.nodes.filter((v) => !ids.includes(v.id))), n.p);
        },
        '−',
      );
      list.lastElementChild.classList.add('danger');
    } else act('Change trigger', () => pick('trigger', 0), '↻');
  } else if (mode === 'ability' || mode === 'add') {
    const add = mode === 'add';
    head(
      add ? 'Add ability' : 'Replace ' + name(at),
      add ? name(at) + ' ' + dirs[dir][2] + ' ' + target[aim(at, dir)] : 'Keep outgoing branches',
    );
    if (add && !q) act('Fuse from hero', () => pick('fuse', at, dir), '＋');
    for (const [k, v] of matches(a)) {
      option(
        v.name,
        description(v),
        () => {
          if (add) {
            const id = Math.max(0, ...u.nodes.map((v) => v.id)) + 1;
            change(() => u.nodes.push({ id, key: nextKey++, k, n: 1, p: at, d: dir }), id);
          } else change(() => (n.k = k));
        },
        'a' + k,
        !add && n.k === k,
      );
    }
  } else if (mode === 'trigger') {
    head('Change trigger');
    for (const [k, v] of matches(t))
      option(v.name, v.line, () => change(() => (u.trigger = k), 0), 't' + k, u.trigger === k);
  } else if (mode === 'target') {
    head(name(at) + ' target', name(n.p) + ' · ' + dirs[n.d][3], at);
    const def = defaultFor(n.p, n.d);
    for (const [k, v] of Object.entries(target))
      option(
        v,
        k === def ? 'Default' : 'Sandbox override',
        () =>
          change(() => {
            if (k === def) delete n.target;
            else n.target = k;
          }, n.p),
        '',
        aim(n.p, n.d) === k,
      );
  } else if (mode === 'hero' || mode === 'fuse') {
    const fuse = mode === 'fuse';
    head(fuse ? 'Fuse from hero' : u ? 'Replace unit' : 'Add unit', teamName[side]);
    for (const h of heroes.toSorted((x, y) => priority(x.name) - priority(y.name))) {
      const row = option(pretty(h.name), t[h.trigger].name + ' · ' + a[h.ability].name + ' +' + h.level, () => {
        if (fuse) {
          const id = Math.max(0, ...u.nodes.map((v) => v.id)) + 1;
          change(
            () => u.nodes.push({ id, key: nextKey++, k: h.ability, n: h.level, p: at, d: dir, donor: h.name }),
            id,
          );
        } else unitChange(() => (draft[side][u ? index : draft[side].length] = base(h)));
      });
      if (row) {
        const img = document.createElement('img');
        img.src = 'data:image/png;base64,' + portraits[h.name];
        img.alt = '';
        row.prepend(img);
      }
    }
  } else if (mode === 'unit') {
    const team = draft[side];
    head(pretty(u.looks[0]), teamName[side] + ' · ' + (index + 1) + ' of ' + team.length);
    option('Edit constellation', name(0), () => pick('inspect', 0), glyph(0));
    act('Replace unit', () => pick('hero'), '↻');
    for (const step of [-1, 1]) {
      const to = index + step;
      if (team[to])
        act(
          step < 0 ? 'Earlier' : 'Later',
          () => unitChange(() => team.splice(to, 0, ...team.splice(index, 1))),
          step < 0 ? '←' : '→',
        );
    }
    act('Remove', () => unitChange(() => team.splice(index, 1)), '−');
    list.lastElementChild.classList.add('danger');
    act('Change trigger', () => pick('trigger', 0), '↻');
  } else if (mode === 'versions') {
    head('Fight versions');
    const info = document.createElement('div');
    info.className = 'hint';
    info.textContent = versionsText;
    list.append(info);
    const credit = document.createElement('div');
    credit.className = 'hint';
    credit.textContent =
      'Icons by Lorc, Delapouite and sbed at Game-icons.net (CC BY 3.0), centred and tinted. Includes original Arena artwork.';
    list.append(credit);
  } else {
    const level = mode === 'level',
      key = level ? 'n' : mode,
      obj = level ? n : mode === 'seed' ? draft : u;
    const label = level ? name(at) + ' level' : { seed: 'Fight seed', hp: 'HP', power: 'Power' }[mode];
    head(label);
    const num = document.createElement('div');
    num.className = 'num';
    list.append(num);
    const field = document.createElement('input');
    Object.assign(field, {
      type: 'number',
      inputMode: 'numeric',
      required: true,
      value: obj[key],
      min: level || mode === 'hp' ? 1 : 0,
      max: mode === 'seed' ? 4294967295 : 1000000000,
    });
    field.setAttribute('aria-label', label);
    btn(num, '−', () => field.stepDown());
    num.append(field);
    btn(num, '+', () => field.stepUp());
    const apply = () => {
      if (field.reportValidity()) change(() => (obj[key] = field.valueAsNumber));
    };
    btn(num, 'Apply', apply, 'apply');
    field.onkeydown = (e) => {
      if (e.key === 'Enter') apply();
    };
  }
  if (!list.childElementCount) list.innerHTML = '<div class="hint">No matches</div>';
}
$('search').oninput = options;
$('seed').onclick = () => pick('seed');
$('face').onclick = () => pick('unit');
$('teams').onclick = teams;
$('undo').onclick = () => {
  const prev = historyStack.pop();
  draft = prev.draft;
  selectTeam(prev.side, prev.index);
  if (u) pick('inspect', prev.at);
  else teams();
};
$('restore').onclick = () => unitChange(() => (draft = copy(original)));
$('edit').onclick = () => {
  draft = copy(current);
  historyStack = [];
  nextKey =
    1 +
    Math.max(
      0,
      ...[original, current].flatMap((f) => [...f.a, ...f.b].flatMap((x) => [x.id, ...x.nodes.map((n) => n.key)])),
    );
  editor.showModal();
  teams();
};
$('cancel').onclick = () => editor.close();
$('run').onclick = () => {
  try {
    const apply = $('choices').querySelector('.apply');
    if (mode !== 'teams' && apply) {
      if (!$('choices').querySelector('input').reportValidity()) return;
      apply.click();
    }
    replay({ ...draft, a: draft.a.map(starting), b: draft.b.map(starting) });
    editor.close();
  } catch (e) {
    $('error').textContent = String(e);
  }
};
new ResizeObserver(() => board()).observe($('path'));
