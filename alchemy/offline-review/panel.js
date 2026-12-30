
// Installed inside the existing v3 corner menu only in the review copy.
const invite = document.createElement('a');
invite.href = 'https://discord.gg/c3UT58M9wb';
invite.textContent = 'Discord';
invite.target = '_blank';
invite.rel = 'noopener noreferrer';
invite.style.cssText = 'display:flex;align-items:center;padding:0 12px;min-height:44px;color:var(--aqua)';
find('menu').append(invite);

const reviewButton = document.createElement('button');
reviewButton.id = 'report-button';
reviewButton.textContent = 'Offline report';
find('menu').append(reviewButton);
const review = document.createElement('section');
review.className = 'left actions';
review.id = 'review';
review.style.cssText = 'width:min(390px,94vw);padding:14px;box-sizing:border-box';
review.innerHTML = `
  <strong>Offline playtest · Unverified guest estimates</strong>
  <p>Count visits, shop choices, layouts, battles and Discord clicks on this device?
  Visit IDs and actions stay in memory. Day markers expire after 30 days. Only anonymous totals remain.
  Nothing is uploaded. You can play either way.</p>
  <button id="decline">Play without counting</button>
  <button id="allow">Count locally</button>
  <output id="summary" style="display:block;text-align:left;white-space:pre-wrap;overflow-wrap:anywhere"></output>
  <div id="tools">
    <button id="retry">Retry last delivery</button>
    <button id="next-day">Revisit next day</button>
    <button id="expire">Advance 30 days</button>
    <button id="failure">Simulate outage</button>
    <details><summary>Actions on this visit</summary><pre style="white-space:pre-wrap;overflow-wrap:anywhere"></pre></details>
  </div>`;
panel.append(review);
const summary = find('summary');
const automated = navigator.webdriver;
const ordinary = eligible(location, automated, parent !== window);
// WebDriver can exercise the entire flow, but only in a distinct fixture store.
const fixture = automated && eligible(location, false, parent !== window);
const storeKey = fixture ? 'review213-fixture' : 'review213';
let meter, sample, needFrame = false, inFight = false, outage = false;
function disable() {
  sample = meter = undefined;
  summary.textContent = 'Counting unavailable. Play is unaffected.';
  find('allow').hidden = find('tools').hidden = true;
  review.querySelector('pre').textContent = '';
}
function safe(fn) {
  try { return fn(); } catch { disable(); }
}
function refresh() {
  if (!meter) return;
  const {counts, until, events} = meter.report();
  if (!until) {
    sample = undefined;
    meter.outage(outage = false);
  }
  find('tools').hidden = !until;
  find('allow').hidden = !!until;
  find('decline').textContent = until ? 'Stop counting' : 'Play without counting';
  find('failure').textContent = outage ? 'Restore collector' : 'Simulate outage';
  summary.textContent = [
    fixture ? 'AUTOMATED FIXTURE ONLY' : 'Local simulation · second-90 · 9d9eab033',
    until ? outage ? 'Collector unavailable' : 'Counting locally' : 'Counting off',
    ...Object.entries(counts).map(([k,v]) => k + '  ' + v)
  ].join('\n');
  review.querySelector('pre').textContent = JSON.stringify(events, null, 2);
}
function reportMenu() {
  safe(refresh);
  showMenu('review','Offline report','#decline');
}
reviewButton.onclick = reportMenu;
find('decline').onclick = () => {
  safe(() => { meter?.allow(false); refresh(); });
  closeMenu();
};
if (!ordinary && !fixture) {
  disable();
  summary.textContent = 'Excluded run. No counting.';
} else safe(() => {
  const offsetKey = storeKey + '-days';
  let offset = Number(sessionStorage.getItem(offsetKey) || 0);
  const now = () => Date.now() + offset*dayMs;
  const random = () => Array.from(crypto.getRandomValues(new Uint32Array(4)),x => x.toString(16).padStart(8,'0')).join('');
  meter = collector({storage:localStorage, now, random, key:storeKey});
  function begin() {
    meter.emit('visit');
    sample = observe(JSON.parse(data.content), meter.emit);
    needFrame = true;
  }
  find('allow').onclick = () => {
    safe(() => { meter.allow(true); begin(); });
    closeMenu();
  };
  invite.onclick = () => safe(() => meter?.emit('inviteClick'));
  find('retry').onclick = () => safe(() => { meter.retry(); refresh(); });
  find('failure').onclick = () => safe(() => { meter.outage(outage = !outage); refresh(); });
  function advance(days) {
    safe(() => {
      offset += days;
      refresh();
      if (meter.status().until) sessionStorage.setItem(offsetKey, offset);
      else sessionStorage.removeItem(offsetKey);
      location.reload();
    });
  }
  find('next-day').onclick = () => advance(1);
  find('expire').onclick = () => advance(30);
  const preference = meter.status();
  if (preference.until) begin();
  else if (!preference.declined) reportMenu();

  // Ask the game for snapshots only at input/save boundaries and during a film.
  // The recap writes the same save as the fight start. Observe each write
  // so even immediate input on the next floor sees a fresh shop snapshot.
  const saveGame = globalThis.gameSave;
  globalThis.gameSave = value => {
    saveGame(value);
    if (sample) needFrame = true;
  };
  const asked = globalThis.gameAsked, receive = globalThis.gameState;
  let nextFilmCheck = 0;
  globalThis.gameAsked = () => asked() || !!sample &&
    (needFrame || game.last[2] === 1 ||
     inFight && performance.now() >= nextFilmCheck);
  globalThis.gameState = raw => {
    receive(raw);
    if (sample) safe(() => {
      needFrame = !!state.held;
      inFight = state.fighting;
      if (inFight) nextFilmCheck = performance.now() + 200;
      sample(state, game.saved);
    });
  };
  const expire = () => safe(() => {
    if (!meter?.status().until || panel.open && !review.hidden) refresh();
  });
  setInterval(expire, 60000);
  addEventListener('pageshow', expire);
  addEventListener('storage', e => { if (e.key === storeKey || !e.key) expire(); });
});
