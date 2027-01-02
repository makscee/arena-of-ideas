// Inlined inside the existing v3 game menu. The tower is never read here.
if (!tune) {
  const root = document.createElement('section');
  root.id = 'puzzles';
  root.hidden = true;
  panel.append(root);
  const css = document.createElement('style');
  css.textContent = `PUZZLE_CSS`;
  corners.append(css);
  const button = document.createElement('button');
  button.id = 'puzzle-menu';
  button.innerHTML = icon('M4 19L12 5l8 14M4 19h16M9 5h6M2 19h4M18 19h4') + 'Puzzles';
  find('menu').insertBefore(button, find('restart'));
  const masks = PUZZLE_MASKS, colors = PUZZLE_COLORS;
  const {abilities, triggers, cost, stack} = JSON.parse(data.content);
  const invoke = (id = '', choice = [], play = false) =>
    JSON.parse(mod.puzzle(id, JSON.stringify(choice), play));
  const progress = new Set();
  const key = id => 'arena-puzzle-v1-' + id;
  const persist = !fixed && !hold && !hash.has('save');
  let catalog, current, choice, board, timer, scroll = 0, selected = null;
  const covered = globalThis.gameCovered;
  globalThis.gameCovered = () => covered() || (panel.open && !root.hidden);
  panel.addEventListener('close', () => {clearTimeout(timer); selected = null;});
  const number = i => String(i + 1).padStart(2, '0');
  const btn = (act, label, cls = '') => `<button data-do="${act}" class="${cls}">${label}</button>`;
  const glyph = (k, color) => `<i aria-hidden="true" style="--mask:url(data:image/png;base64,${masks[k]});--tone:${color}"></i>`;
  const symbol = a => glyph('a' + a, '#' + colors[abilities[a].colour]);
  const top = (title, right, back) => `<header>${back ? btn('list','‹ Puzzles') : ''}<h2>${title}</h2><span>${right}</span>${btn('exit','Back to game')}</header>`;
  const done = p => progress.has(p.id);
  function list() {
    clearTimeout(timer);
    catalog ??= invoke();
    if (persist) try {
      for (const p of catalog) if (localStorage.getItem(key(p.id)) === '1') progress.add(p.id);
    } catch {}
    const left = catalog.filter(p => !done(p)).length;
    const groups = ['Basics', 'Abilities', 'Interactions'];
    const group = p => Object.hasOwn(abilities, p.id) ? 1 :
      ['formation','target','stack','fusion','chains'].includes(p.id) ? 0 : 2;
    root.innerHTML = top('Puzzles', `${left} remaining · ${catalog.length} total`) +
      `<div class="library">${groups.map((label, n) => {
        const rows = catalog.filter(p => group(p) === n);
        return `<h3>${label} <small>${rows.filter(done).length} / ${rows.length}</small></h3><div class="entries">` +
          rows.map(p => {
            const i = catalog.indexOf(p);
            return btn('open-' + i, `<small>${number(i)}</small>${n === 1 ? symbol(p.id) : ''}${p.name}<b>${done(p) ? '✓' : ''}</b>`,done(p) ? 'solved' : '');
          }).join('') + '</div>';
      }).join('')}</div>`;
    showMenu('puzzles','Puzzles','button');
    find('dismiss').hidden = true;
    root.scrollTop = scroll;
  }
  button.onclick = list;
  // A shareable entry point opens the same catalog without starting a run.
  if (hash.has('puzzles')) {
    const ready = globalThis.gameFrame;
    globalThis.gameFrame = left => {
      ready(left);
      if (!left) {
        globalThis.gameFrame = ready;
        queueMicrotask(list);
      }
    };
  }
  const stat = (p,hp) => `<span class="stats"><strong>${p}<small> ATK</small></strong><strong>${hp}<small> HP</small></strong></span>`;
  function piece(u, action) {
    const selectedClass = action === 'unit-' + selected ? ' selected' : '';
    const trigger = u.trigger && triggers[u.trigger];
    const input = {
      adeath:'Fallen ally’s max HP', edeath:'Fallen enemy’s max HP',
      strike:'Attack power', taken:'Incoming damage', dealt:'Damage dealt',
      asummon:'Summon HP', esummon:'Summon HP', start:'Starts at 0'
    }[u.trigger];
    const kit = !trigger ? '' : `<span class="wake">${glyph('t'+u.trigger,'#62e5ea')}<span>${trigger.name}${input ? '<small>'+input+'</small>' : ''}</span></span>` +
      u.nodes.map(n => {
        const a = abilities[n.ability];
        const target = {
          'adeath:source':'the killer', 'edeath:source':'the killer', 'taken:source':'the attacker',
          'strike:same':'the struck enemy', 'asummon:same':'the new ally', 'esummon:same':'the summon',
          'dealt:source':'the attacker', 'adebuff:same':'the debuffed ally', 'edebuff:same':'the debuffed enemy',
          'ashield:same':'the shielded ally', 'eshield:same':'the shielded enemy',
          'ehp:same':'the healed enemy', 'ahp:same':'the healed ally'
        }[u.trigger+':'+n.who] || n.whom;
        return `<span class="node">${symbol(n.ability)}<span>${a.name} +${n.level}<small>${n.parent < 0 ? '' : '↳ '}${a.line.replace('{}',target)}</small></span></span>`;
      }).join('');
    const content = stat(u.p,u.hp) + kit;
    return action ? btn(action,content,'piece'+selectedClass) : `<div class="piece">${content}</div>`;
  }
  const tips = {
    order:'Buy from the shop. Tap two allies to swap them or drag to reorder.',
    target:'Choose where Shield goes.',
    stack:'Try stacking the matching ability.',
    fusion:'Both units have fought. Choose which ability starts the fusion.',
    chains:'Choose the order of the two abilities.'
  };
  function edit(next = []) {
    clearTimeout(timer);
    selected = null;
    choice = next;
    const p = catalog[current];
    board = invoke(p.id, choice);
    const {mode,team,offers,enemy,gold} = board;
    const order = mode === 'order';
    const allies = team.map((u,i) => piece(u,order ? 'unit-'+i : ''));
    if (order) for (let i=team.length;i<offers.length;i++)
      allies.push(`<div class="space" data-slot="${i}">${i === 0 ? 'Front' : i === offers.length-1 ? 'Rear' : 'Middle'}</div>`);
    const labels = {
      target:['Self','Ally','Enemy'],
      fusion:['Separate','Shield first','Strength first'],
      chains:['Shield → Strength','Strength → Shield']
    };
    let controls;
    if (labels[mode]) {
      controls = labels[mode].map((label,i)=>btn('pick-'+i,label, i === (choice.length ? choice[0]+1 : 0) ? 'selected' : '')).join('');
    } else {
      controls = offers.map((u,i)=>u ? piece(u,'buy-'+i) : '').join('');
      if (controls) controls = `<div class="price">Shop · ${gold} gold<small>${order ? cost + ' per unit' : 'Stack for ' + stack}</small></div>` + controls;
      else controls = '<span class="ready">All pieces placed</span>';
    }
    root.innerHTML = top(number(current)+' · '+p.name,done(p)?'✓ Solved':'',true) +
      `<div class="table"><div class="sides">
        <div><h3>Your team <small>Front →</small></h3><div class="pieces allies">${allies.join('')}</div></div>
        <div><h3>Enemy <small>← Front</small></h3><div class="pieces foes">${enemy.map(u=>piece(u)).join('')}</div></div>
      </div><div class="offers">${controls}</div></div>
      <footer><span>${tips[mode]}</span>${btn('reset','Reset')}${btn('fight','Fight','primary')}</footer>`;
    root.scrollTop = 0;
    root.querySelector('[data-do="fight"]').disabled = !team.length;
  }
  function buy(i, place = choice.length) {
    if (board.mode === 'stack') return edit([0]);
    const next = choice.slice();
    next.splice(place,0,i);
    edit(next);
  }
  function select(i) {
    if (selected === null) {
      selected = i;
      root.querySelector('[data-do="unit-'+i+'"]').classList.add('selected');
      root.querySelector('footer span').textContent = 'Tap another ally to swap.';
    } else {
      const next = choice.slice();
      [next[i],next[selected]] = [next[selected],next[i]];
      edit(next);
    }
  }
  // Touch and mouse share the same drag. Keep taps and keyboard activation native.
  let drag;
  root.onpointerdown = e => {
    const source = e.target.closest('button.piece');
    if (!source || !e.isPrimary || e.button !== 0) return;
    drag = {source,x:e.clientX,y:e.clientY,id:e.pointerId};
  };
  root.onpointermove = e => {
    if (!drag || drag.id !== e.pointerId) return;
    if (!drag.ghost && Math.hypot(e.clientX-drag.x,e.clientY-drag.y)>7) {
      drag.source.setPointerCapture(e.pointerId);
      drag.ghost = drag.source.cloneNode(true);
      drag.ghost.classList.add('ghost');
      root.append(drag.ghost);
    }
    if (drag.ghost) {
      drag.ghost.style.left = e.clientX+'px';
      drag.ghost.style.top = e.clientY+'px';
    }
  };
  const cancel = () => {drag?.ghost?.remove();drag = null;};
  root.onpointercancel = cancel;
  root.onpointerup = e => {
    if (!drag || drag.id !== e.pointerId) return;
    if (!drag.ghost) return cancel();
    const [action,n] = drag.source.dataset.do.split('-');
    const dest = document.elementFromPoint(e.clientX,e.clientY)?.closest('.allies');
    cancel();
    if (!dest) return edit(choice);
    const index = [...dest.children].findIndex(x => {
      const rect=x.getBoundingClientRect();
      return e.clientX>=rect.left && e.clientX<=rect.right;
    });
    if (action === 'buy') return buy(+n,index<0?choice.length:index);
    const next = choice.slice();
    next.splice(index<0?choice.length:index,0,...next.splice(+n,1));
    edit(next);
  };
  panel.addEventListener('close',cancel);
  // Render the event log returned by the battle. IDs stay with units as ranks change.
  let events, frame, playing, battle;
  function describe(e) {
    switch (e.type) {
      case 'begin': return 'Battle start';
      case 'strike': return e.unit+' strikes '+e.target+' for '+e.a;
      case 'trigger': return e.unit+' · '+triggers[e.trigger].name+' · '+e.a;
      case 'node': {
        const amount = e.from.a + ' + ' + e.level;
        const extra = e.a - e.from.a - e.level;
        const effects = e.targets.map(t => {
          const values = ['damage','shield','strength','vitality','summon','expose','thorns','plague','bomb','heal','rob'];
          const k = values.find(k => k in t);
          if (!k) return t.unit;
          const sign = k==='rob' || (e.ability==='cleanse' && k!=='heal') ? '−' : '';
          const label = {summon:'HP', heal:'HP healed', strength:'power', vitality:'bonus HP', hp:'HP'}[t.what||k];
          return t.unit+' '+sign+t[k]+' '+(label || t.what || k);
        });
        return e.unit+' · '+abilities[e.ability].name+' · '+(e.fizzle ? 'No target' :
          amount+(extra>0?' + '+extra:'')+' = '+e.a+
          (e.sacrifice?' · Sacrifice '+e.sacrifice:'')+(effects.length?' → '+effects.join(', '):''));
      }
      case 'slam': return e.hits.map(h => h.unit+' −'+h.lost+' HP'+(h.soak?' · '+h.soak+' blocked':'')).join('   ');
      case 'death': return e.unit+' falls';
      case 'summon': return e.unit+' joins the fight';
      case 'bomb': return e.unit+' · Bomb '+e.n;
      case 'fatigue': return 'Fatigue '+e.percent+'%';
      case 'spent': return 'No activations left';
      case 'end': return {A:'Victory',B:'Defeat',draw:'Draw'}[e.winner];
    }
  }
  function replay() {
    clearTimeout(timer);
    const e = events[frame], last = frame === events.length-1, win = battle.winner === 'A';
    const p = catalog[current];
    const row = side => Object.entries(e.after).filter(([id,s])=>id[0]===side && s.alive)
      .sort((a,b)=>a[1].rank-b[1].rank).map(([id,s])=>{
        const u = battle.units.find(u => u.id===id);
        const effects = ['sh','plague','bomb','expose','thorns','siphoned']
          .filter(k=>s[k]).map(k=>(k==='sh'?'Shield':k)+' '+s[k]).join(' · ');
        return `<div class="piece ${e.unit===id?'active':''}"><b>${id} ${u.nodes.map(n=>symbol(n.ability)).join('')}${u.look || ''}</b>
          ${stat(s.p,s.hp)}<small>${effects}</small></div>`;
      }).join('');
    const log = events.slice(Math.max(0,frame-3),frame+1).map(ev=>
      `<div><small>${ev.turn?'T'+ev.turn:''}</small>${describe(ev)}</div>`).join('');
    root.innerHTML = top(number(current)+' · '+p.name, 'Turn '+e.turn,true)+
      `<div class="table"><div class="sides replay">
       <div><h3>Your team</h3><div class="pieces allies">${row('A')}</div></div>
       <div><h3>Enemy</h3><div class="pieces foes">${row('B')}</div></div>
       </div><div class="events ${last?(win?'won':'lost'):''}" aria-live="polite">${log}</div></div>
       <footer><span>${frame+1} / ${events.length}</span>${btn('edit','Edit')}
        ${btn('prev','‹')}${btn('pause',last?'Replay':playing?'Pause':'Play')}${btn('step','›')}
        ${last ? win ? (current+1<catalog.length ? btn('next','Next puzzle','primary'):btn('list','Puzzles','primary')) : btn('reset','Retry','primary') : btn('end','Result','primary')}
       </footer>`;
    root.querySelector('[data-do="prev"]').disabled = frame===0;
    root.querySelector('[data-do="step"]').disabled = last;
    if (playing && !last) timer=setTimeout(()=>{frame++;replay();},e.type==='node'?1150:640);
  }
  function fight() {
    battle = invoke(catalog[current].id, choice, true).battle;
    if (battle.winner === 'A') {
      const id = catalog[current].id;
      progress.add(id);
      if (persist) try {localStorage.setItem(key(id),'1');} catch {}
    }
    events = battle.events.filter(e=>describe(e));
    frame=0; playing=true;
    replay();
  }
  root.onclick = e => {
    const action = e.target.closest('button')?.dataset.do;
    if (!action) return;
    const [cmd,arg] = action.split('-');
    switch(cmd) {
      case 'exit': return closeMenu();
      case 'list': return list();
      case 'open': scroll=root.scrollTop; current=+arg; return edit();
      case 'reset': return edit();
      case 'edit': return edit(choice);
      case 'next': current++; return edit();
      case 'pick': return edit(+arg?[+arg-1]:[]);
      case 'buy': return buy(+arg);
      case 'unit': return select(+arg);
      case 'fight': return fight();
      case 'prev': frame=Math.max(0,frame-1); playing=false; break;
      case 'step': frame=Math.min(events.length-1,frame+1); playing=false; break;
      case 'end': frame=events.length-1; playing=false; break;
      case 'pause':
        if (frame===events.length-1) {frame=0;playing=true;}
        else playing=!playing;
        break;
      default: return;
    }
    replay();
  };
}
