// Arena of Ideas — hosted streaming WASM loader, 2025 Lobby overlay,
// account/Telegram auth client, authoritative server sync, and /b/<id> replays.

const BASE_PREFIX = (typeof window.__ARENA_BASE__ === 'string' && window.__ARENA_BASE__ !== '__PUBLIC_BASE__')
  ? window.__ARENA_BASE__
  : '';

function apiUrl(path) {
  return `${BASE_PREFIX}${path}`;
}

function appUrl(path) {
  return `${BASE_PREFIX}${path}`;
}

const urlParams = new URLSearchParams(window.location.search);
const devMode = urlParams.get('dev') === '1' || urlParams.get('mode') === 'sandbox';
const fixtureParam = urlParams.get('fixture') || null;

function detectInitialReplayId() {
  const rel = BASE_PREFIX && window.location.pathname.startsWith(BASE_PREFIX)
    ? window.location.pathname.slice(BASE_PREFIX.length)
    : window.location.pathname;
  const m = rel.match(/^\/[bc]\/([A-Za-z0-9_-]{4,32})\/?$/);
  return m ? m[1] : null;
}

function clearStaleClientStorage() {
  for (const storeName of ['localStorage', 'sessionStorage']) {
    try {
      const store = window[storeName];
      if (!store) continue;
      const toRemove = [];
      for (let i = 0; i < store.length; i++) {
        const k = store.key(i);
        if (k && /^arena_(?:legacy|run|session|online|chains|tower|shop|battle|audio|prefs|state)/i.test(k)) {
          toRemove.push(k);
        }
      }
      for (const k of toRemove) store.removeItem(k);
    } catch (_) {}
  }
}

// --- Web Audio & Clipboard bridge (matches single-file index.html) ---
document.getElementById('arena').addEventListener('keydown', event => {
  if ((event.metaKey || event.ctrlKey) && !event.altKey && /^[cxv]$/i.test(event.key)) {
    event.stopImmediatePropagation();
  }
}, true);

let selection = '';
globalThis.arenaSelection = value => { selection = value; };

let audioCtx = null;
const activeSlots = new Map();
const audioLog = {
  unlocked: false,
  state: 'uninitialized',
  cues: [],
  events: [],
  maxActive: 0,
  music: { active: false, volume: 0, track: null, playing: false },
};
globalThis.arenaAudioLog = audioLog;

const musicOrder = [1, 2, 3, 4, 5, 6, 7, 8, 9];
const musicTrims = [0.317, 0.252, 0.444, 0.352, 0.214, 0.205, 0.163, 0.246, 0.302];
for (let i = musicOrder.length - 1; i > 0; i--) {
  const j = Math.floor(Math.random() * (i + 1));
  [musicOrder[i], musicOrder[j]] = [musicOrder[j], musicOrder[i]];
}
let musicIdx = 0;
let musicEl = null;
let musicBroken = false;

function currentMusicTrim() {
  const n = musicOrder[musicIdx] || 1;
  return musicTrims[n - 1] ?? 0.25;
}

function playNextMusicTrack(vol) {
  if (musicBroken || self.origin === 'null') return;
  if (!musicEl) {
    musicEl = new Audio();
    musicEl.preload = 'auto';
    musicEl.addEventListener('ended', () => {
      musicIdx = (musicIdx + 1) % musicOrder.length;
      if (audioLog.music.active && audioLog.music.volume > 0.001) {
        playNextMusicTrack(audioLog.music.volume);
      }
    });
    musicEl.addEventListener('error', () => {
      musicBroken = true;
      audioLog.music.playing = false;
    });
  }
  const n = musicOrder[musicIdx];
  const src = appUrl(`/music/${encodeURIComponent(`game theme ${n}.ogg`)}`);
  if (!musicEl.src || !musicEl.src.endsWith(encodeURIComponent(`game theme ${n}.ogg`))) {
    musicEl.src = src;
  }
  musicEl.volume = Math.max(0, Math.min(1, vol * currentMusicTrim()));
  audioLog.music.track = `game theme ${n}.ogg`;
  musicEl.play().then(() => { audioLog.music.playing = true; }).catch(() => { audioLog.music.playing = false; });
}

globalThis.arenaUpdateMusic = (active, volume) => {
  const vol = Math.max(0, Math.min(1, volume));
  audioLog.music.active = Boolean(active);
  audioLog.music.volume = vol;
  if (!audioLog.unlocked || !active || vol <= 0.001) {
    if (musicEl && !musicEl.paused) musicEl.pause();
    audioLog.music.playing = false;
    return;
  }
  if (musicBroken || self.origin === 'null') return;
  if (!musicEl || !musicEl.src) {
    playNextMusicTrack(vol);
  } else {
    musicEl.volume = Math.max(0, Math.min(1, vol * currentMusicTrim()));
    if (musicEl.paused) {
      musicEl.play().then(() => { audioLog.music.playing = true; }).catch(() => { audioLog.music.playing = false; });
    }
  }
};

function unlockAudio() {
  try {
    const Ctx = window.AudioContext || window.webkitAudioContext;
    if (!Ctx) return;
    if (!audioCtx) audioCtx = new Ctx();
    if (audioCtx.state === 'suspended') {
      audioCtx.resume().then(() => { audioLog.state = audioCtx.state; }).catch(() => {});
    }
    audioLog.unlocked = true;
    audioLog.state = audioCtx.state;
  } catch (_) {}
}

function stopSlot(slot) {
  const entry = activeSlots.get(slot);
  if (!entry) return;
  activeSlots.delete(slot);
  try {
    const now = audioCtx ? audioCtx.currentTime : 0;
    entry.gain.gain.cancelScheduledValues(now);
    entry.gain.gain.setValueAtTime(entry.gain.gain.value, now);
    entry.gain.gain.linearRampToValueAtTime(0.0001, now + 0.012);
    entry.source.stop(now + 0.015);
  } catch (_) {
    try { entry.source.stop(); } catch (_) {}
  }
}

globalThis.arenaUnlockAudio = unlockAudio;
globalThis.arenaStopAudio = slot => {
  if (slot < 0) {
    for (const k of [...activeSlots.keys()]) stopSlot(k);
  } else {
    stopSlot(slot);
  }
};

for (const ev of ['pointerdown', 'keydown']) {
  window.addEventListener(ev, unlockAudio, { capture: true, passive: true });
}

globalThis.arenaPlayStereo = (left, right, sampleRate, volume, rate, slot, cue) => {
  try {
    if (!audioLog.unlocked) return;
    if (!audioCtx) unlockAudio();
    if (!audioCtx) return;
    if (audioCtx.state === 'suspended') audioCtx.resume().catch(() => {});
    stopSlot(slot);
    const len = Math.min(left.length, right.length);
    const buffer = audioCtx.createBuffer(2, len, sampleRate);
    buffer.getChannelData(0).set(left.subarray(0, len));
    buffer.getChannelData(1).set(right.subarray(0, len));
    const source = audioCtx.createBufferSource();
    source.buffer = buffer;
    source.playbackRate.value = Math.max(0.5, Math.min(2.0, rate));
    const gain = audioCtx.createGain();
    const clampedVol = Math.max(0, Math.min(2.5, volume));
    gain.gain.value = clampedVol;
    source.connect(gain);
    gain.connect(audioCtx.destination);
    const entry = { source, gain };
    activeSlots.set(slot, entry);
    if (activeSlots.size > audioLog.maxActive) audioLog.maxActive = activeSlots.size;
    source.onended = () => {
      if (activeSlots.get(slot) === entry) activeSlots.delete(slot);
    };
    source.start();
    audioLog.state = audioCtx.state;
    audioLog.cues.push(cue);
    if (audioLog.cues.length > 64) audioLog.cues.shift();
  } catch (_) {}
};

for (const type of ['copy', 'cut']) {
  document.addEventListener(type, event => {
    if (!selection || !event.clipboardData) return;
    event.clipboardData.setData('text/plain', selection);
    event.preventDefault();
    if (type === 'copy') event.stopImmediatePropagation();
  }, true);
}

// --- Online App State ---
const state = {
  meLoaded: false,
  wasmReady: false,
  wasmMod: null,
  player: null,
  activeRun: null,
  tower: null,
  telegram: { enabled: false, bot: 'arenaofideas_bot' },
  inGame: false,
  authEpoch: 0,
  loggingOut: false,
  guestSubmitting: false,
  wantEnter: null, // { forceNew, playerId, runId, revision, authEpoch } | null
  initialReplayId: detectInitialReplayId(),
  replayActive: false,
  tgFlowId: 0,
  tgSession: null, // { flowId, code, pollSecret, url, timer, mode }
  tgInFlightPoll: null, // raw /poll HTTP promise only (never the post-poll handler)
  tgCancelDrain: Promise.resolve(), // shared drain chain for Cancel -> Logout
  mutationInFlight: false,
};

const el = id => document.getElementById(id);

let toastTimer = null;
function showToast(msg) {
  const t = el('toast');
  t.textContent = msg;
  t.classList.remove('hidden');
  if (toastTimer) clearTimeout(toastTimer);
  toastTimer = setTimeout(() => t.classList.add('hidden'), 2600);
}

async function apiJson(method, path, body) {
  const opts = {
    method,
    credentials: 'same-origin',
    headers: {},
  };
  if (body !== undefined) {
    opts.headers['Content-Type'] = 'application/json';
    opts.body = JSON.stringify(body);
  }
  const resp = await fetch(apiUrl(path), opts);
  const data = await resp.json().catch(() => ({}));
  if (!resp.ok) {
    const err = new Error(data.error || `Request failed (${resp.status})`);
    err.status = resp.status;
    throw err;
  }
  return data;
}

function escapeHtml(s) {
  return String(s).replace(/[&<>"']/g, ch => ({
    '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;',
  }[ch]));
}

function formatUnitName(u) {
  if (!u) return 'Plain';
  if (Array.isArray(u.bases)) {
    return u.bases.join('+');
  }
  if (!u.hero) return 'Plain';
  if (typeof u.hero === 'string') return u.hero;
  const bases = u.hero.bases || [];
  if (bases.length <= 1) return bases[0] || 'Unit';
  return bases.map((b, i) => {
    const mid = Math.floor(b.length / 2);
    return (i === 0 ? b.slice(0, mid) : b.slice(mid)).slice(0, 3);
  }).join('');
}

function renderCrownPreview() {
  const tower = state.tower;
  if (!tower) return;
  el('tower-height-pill').textContent = `Tower · Floor ${tower.height}`;
  const crown = tower.crown;
  el('crown-floor-label').textContent = `Current Crown · Floor ${crown.floor} (Pwr / HP)`;
  el('crown-owner').textContent = crown.ownerName;
  const botBadge = el('crown-bot-badge');
  botBadge.classList.toggle('hidden', !crown.isBot);
  const defEl = el('crown-defenses');
  if (crown.defenses > 0) {
    defEl.textContent = `· ${crown.defenses} ${crown.defenses === 1 ? 'defense' : 'defenses'}`;
    defEl.classList.remove('hidden');
  } else {
    defEl.classList.add('hidden');
  }
  const unitsEl = el('crown-units');
  const team = [...(crown.team || [])].reverse();
  unitsEl.innerHTML = team.map(u => {
    const name = escapeHtml(formatUnitName(u));
    const pwr = u.stats?.power ?? u.power ?? 0;
    const hp = u.stats?.health ?? u.health ?? 0;
    const lvl = typeof u.hero === 'object' && u.hero && u.hero.lvl > 1 ? ` L${u.hero.lvl}` : '';
    return `<span class="unit-chip"><span class="uname">${name}${lvl}</span><span class="upwr">${pwr}</span>/<span class="uhp">${hp}</span></span>`;
  }).join('');
}

function renderLobbyAuth() {
  const authCard = el('auth-card');
  const guestForm = el('guest-panel');
  const authedPanel = el('authed-panel');
  const p = state.player;
  const tgEnabled = Boolean(state.telegram?.enabled);
  const loadingReplay = Boolean(state.initialReplayId || (state.replayActive && !state.wasmReady));
  if (authCard) authCard.classList.toggle('hidden', loadingReplay);
  el('lobby-tg-btn').classList.toggle('hidden', !tgEnabled);
  el('lobby-tg-divider').classList.toggle('hidden', !tgEnabled);
  el('lobby-logout-confirm')?.classList.add('hidden');

  if (!p) {
    guestForm.classList.remove('hidden');
    authedPanel.classList.add('hidden');
    const readyForGuest = state.meLoaded;
    el('guest-username-input').disabled = !readyForGuest;
    el('guest-enter-btn').disabled = !readyForGuest;
    el('guest-enter-btn').textContent = !readyForGuest
      ? 'Checking session…'
      : state.wasmReady
        ? 'Enter the Tower'
        : 'Enter the Tower (loading…)';
  } else {
    guestForm.classList.add('hidden');
    authedPanel.classList.remove('hidden');
    el('authed-username').textContent = p.username;
    el('authed-tg-badge').classList.toggle('hidden', !p.telegramLinked);
    el('authed-link-tg-btn').classList.toggle('hidden', !tgEnabled || p.telegramLinked);
    const run = state.activeRun;
    const playBtn = el('authed-play-btn');
    const freshBtn = el('authed-fresh-btn');
    if (run && !run.over) {
      const floor = run.run.shop.floor;
      const lives = run.run.lives;
      const gold = run.run.shop.gold;
      playBtn.textContent = state.wasmReady
        ? `Continue Run · Floor ${floor} (${lives}❤ · ${gold}g)`
        : `Continue Run · Floor ${floor} (loading…)`;
      freshBtn.classList.remove('hidden');
    } else {
      playBtn.textContent = state.wasmReady ? 'Start New Run' : 'Start New Run (loading…)';
      freshBtn.classList.add('hidden');
    }
  }
}

function renderAccountModal() {
  const p = state.player;
  if (!p) return;
  const tgEnabled = Boolean(state.telegram?.enabled);
  el('acct-username').textContent = p.username;
  el('acct-rename-input').value = p.username;
  el('acct-tg-card').classList.toggle('hidden', !tgEnabled && !p.telegramLinked);
  el('acct-tg-linked').classList.toggle('hidden', !p.telegramLinked);
  el('acct-tg-unlinked').classList.toggle('hidden', p.telegramLinked || !tgEnabled);
  if (p.tgUsername) {
    el('acct-tg-handle').textContent = `@${p.tgUsername}`;
  } else {
    el('acct-tg-handle').textContent = 'Connected';
  }
  el('acct-error').textContent = '';
  el('acct-logout-confirm')?.classList.add('hidden');
}

async function stopTelegramPoll(notifyServer = false, bumpFlow = true) {
  const prev = state.tgSession;
  if (bumpFlow) state.tgFlowId += 1;
  if (prev?.timer) {
    clearTimeout(prev.timer);
  }
  state.tgSession = null;
  el('lobby-tg-sheet').classList.add('hidden');
  el('acct-tg-sheet').classList.add('hidden');

  const inFlight = state.tgInFlightPoll;
  const drain = (async () => {
    if (notifyServer && prev?.code && prev?.pollSecret) {
      await apiJson('POST', '/api/auth/telegram/cancel', {
        code: prev.code,
        pollSecret: prev.pollSecret,
      }).catch(() => {});
    }
    if (inFlight) {
      await inFlight.catch(() => {});
    }
  })();
  // Chain onto shared drain promise so Cancel followed immediately by Logout still drains the poll.
  const combined = state.tgCancelDrain.then(() => drain, () => drain);
  state.tgCancelDrain = combined;
  await combined;
}

async function startTelegramFlow(where) {
  if (!state.telegram?.enabled || state.loggingOut) return;
  // Capture flow generation BEFORE awaiting cancellation so a logout/supersede invalidates us cleanly.
  const flowId = ++state.tgFlowId;
  const authEpoch = state.authEpoch;
  await stopTelegramPoll(true, false);
  if (flowId !== state.tgFlowId || authEpoch !== state.authEpoch || state.loggingOut) return;

  const sheetId = where === 'acct' ? 'acct-tg-sheet' : 'lobby-tg-sheet';
  const linkId = where === 'acct' ? 'acct-tg-link' : 'lobby-tg-link';
  const statusId = where === 'acct' ? 'acct-tg-status' : 'lobby-tg-status';
  const errId = where === 'acct' ? 'acct-error' : 'lobby-error';
  el(errId).textContent = '';

  try {
    const data = await apiJson('POST', '/api/auth/telegram/start', {});
    if (flowId !== state.tgFlowId || authEpoch !== state.authEpoch || state.loggingOut) {
      // Cancelled or superseded while /start was in flight: invalidate server-side.
      apiJson('POST', '/api/auth/telegram/cancel', {
        code: data.code,
        pollSecret: data.pollSecret,
      }).catch(() => {});
      return;
    }
    el(linkId).href = data.url;
    el(statusId).textContent = 'Open Telegram, press Start, then tap Yes to confirm.';
    el(sheetId).classList.remove('hidden');

    const session = {
      flowId,
      code: data.code,
      pollSecret: data.pollSecret,
      url: data.url,
      timer: null,
      mode: data.mode,
    };
    state.tgSession = session;

    const scheduleNext = () => {
      if (state.tgFlowId !== flowId || state.tgSession !== session) return;
      session.timer = setTimeout(pollOnce, 1600);
    };

    const pollOnce = async () => {
      if (state.tgFlowId !== flowId || state.tgSession !== session) return;
      const pollReq = apiJson('POST', '/api/auth/telegram/poll', {
        code: session.code,
        pollSecret: session.pollSecret,
      });
      state.tgInFlightPoll = pollReq;
      let res;
      try {
        res = await pollReq;
      } catch (e) {
        if (state.tgInFlightPoll === pollReq) state.tgInFlightPoll = null;
        if (state.tgFlowId !== flowId || state.tgSession !== session) return;
        el(statusId).textContent = `Waiting for Telegram… (${e.message})`;
        scheduleNext();
        return;
      } finally {
        if (state.tgInFlightPoll === pollReq) state.tgInFlightPoll = null;
      }
      if (state.tgFlowId !== flowId || state.tgSession !== session) return;
      if (res.status === 'ready') {
        await stopTelegramPoll(false);
        if (state.loggingOut) return;
        state.wantEnter = null;
        const postEpoch = ++state.authEpoch;
        try {
          await refreshMe();
        } catch (err) {
          if (postEpoch === state.authEpoch && !state.loggingOut) {
            el(errId).textContent = `Signed in, but could not refresh session: ${err.message}`;
          }
          return;
        }
        if (postEpoch !== state.authEpoch || state.loggingOut) return;
        renderLobbyAuth();
        renderAccountModal();
        showToast(`Signed in as ${res.player.username}`);
        if (state.inGame) {
          pushOnlineSyncToWasm();
        } else if (state.wasmReady) {
          await enterGame(false);
        }
        return;
      }
      if (res.status === 'declined') {
        await stopTelegramPoll(false);
        el(errId).textContent = 'Declined in Telegram (or already linked to another account).';
        return;
      }
      if (res.status === 'expired') {
        await stopTelegramPoll(false);
        el(errId).textContent = 'Telegram link expired — try again.';
        return;
      }
      scheduleNext();
    };
    scheduleNext();
  } catch (e) {
    if (flowId !== state.tgFlowId || authEpoch !== state.authEpoch) return;
    el(errId).textContent = e.message;
  }
}

function recoverToLobby(message) {
  state.player = null;
  state.activeRun = null;
  state.inGame = false;
  state.replayActive = false;
  state.wantEnter = null;
  clearStaleClientStorage();
  el('account-overlay').classList.add('hidden');
  el('replay-banner').classList.add('hidden');
  el('lobby-overlay').classList.remove('hidden');
  if (message) {
    el('lobby-error').textContent = message;
  }
  renderLobbyAuth();
}

async function refreshMe() {
  if (state.loggingOut) return;
  const epoch = state.authEpoch;
  const prevPlayerId = state.player?.id ?? null;
  const data = await apiJson('GET', '/api/me');
  // Discard stale session refresh if logout/login happened while /api/me was in flight.
  if (epoch !== state.authEpoch || state.loggingOut) return;
  state.meLoaded = true;
  state.player = data.player || null;
  state.activeRun = data.activeRun || null;
  state.tower = data.tower || null;
  if (data.telegram) state.telegram = data.telegram;
  if (!state.player) {
    clearStaleClientStorage();
    if (state.inGame) {
      recoverToLobby('Your session expired or the Tower was reset. Sign in to start a fresh run.');
    }
  }
  if (state.wantEnter && state.wantEnter.playerId !== (state.player?.id ?? null)) {
    state.wantEnter = null;
  }
  if (prevPlayerId && prevPlayerId !== (state.player?.id ?? null)) {
    state.wantEnter = null;
  }
  renderCrownPreview();
  renderLobbyAuth();
}

function pushOnlineSyncToWasm() {
  if (!state.wasmReady || !state.wasmMod) return;
  const payload = {
    player: state.player,
    run: state.activeRun,
    tower: state.tower,
    devMode,
  };
  state.wasmMod.arena_online_sync(JSON.stringify(payload));
}

async function enterGame(forceNew, expected = null) {
  unlockAudio();
  if (!state.player || state.loggingOut) return;
  const authEpoch = state.authEpoch;
  const playerId = state.player.id;
  const expRunId = expected ? expected.runId : (state.activeRun?.id ?? null);
  const expRev = expected ? expected.revision : (state.activeRun?.revision ?? null);
  if (!state.wasmReady) {
    state.wantEnter = {
      forceNew: Boolean(forceNew),
      playerId,
      runId: expRunId,
      revision: expRev,
      authEpoch,
    };
    renderLobbyAuth();
    return;
  }
  try {
    const payload = { forceNew: Boolean(forceNew) };
    if (forceNew && expRunId != null && expRev != null) {
      payload.expectedRunId = expRunId;
      payload.expectedRevision = expRev;
    }
    // A fixture reload must request the same roster. Preserve an active normal run on Continue.
    const shop = state.activeRun?.run?.shop;
    const resumingFixture = shop?.is_walk_fixture || shop?.is_stack_fixture;
    if (fixtureParam && (forceNew || !state.activeRun || state.activeRun.over || resumingFixture)) {
      payload.fixture = fixtureParam;
    }
    const res = await apiJson('POST', '/api/run/start', payload);
    if (state.authEpoch !== authEpoch || state.player?.id !== playerId || state.loggingOut) {
      return;
    }
    state.activeRun = res.run;
    if (res.tower) state.tower = res.tower;
    state.inGame = true;
    state.replayActive = false;
    el('lobby-overlay').classList.add('hidden');
    el('account-overlay').classList.add('hidden');
    pushOnlineSyncToWasm();
    el('arena').focus();
  } catch (e) {
    if (state.authEpoch !== authEpoch) return;
    if (e.status === 401) {
      recoverToLobby('Your session expired or the Tower was reset. Sign in to start a fresh run.');
    } else {
      el('lobby-error').textContent = e.message;
    }
    await refreshMe().catch(() => {});
  }
}

async function openReplayById(battleId, pushUrl = true) {
  try {
    const battle = await apiJson('GET', `/api/battles/${encodeURIComponent(battleId)}`);
    if (pushUrl) {
      window.history.pushState({ replay: battleId }, '', appUrl(`/b/${battleId}`));
    }
    state.replayActive = true;
    if (!state.wasmReady) {
      el('replay-banner').textContent = `Loading replay · Floor ${battle.floor} · ${battle.leftName} vs ${battle.rightName}…`;
      el('replay-banner').classList.remove('hidden');
      state.pendingReplay = battle;
      renderLobbyAuth();
      return;
    }
    el('lobby-overlay').classList.add('hidden');
    el('account-overlay').classList.add('hidden');
    el('replay-banner').classList.add('hidden');
    state.initialReplayId = null;
    state.wasmMod.arena_online_open_replay(JSON.stringify(battle));
    el('arena').focus();
  } catch (e) {
    showToast(e.message || 'Replay not found');
    state.initialReplayId = null;
    state.replayActive = false;
    el('replay-banner').classList.add('hidden');
    if (!state.inGame) {
      el('lobby-overlay').classList.remove('hidden');
      renderLobbyAuth();
    }
  }
}

async function copyReplayUrl(battleId) {
  const url = `${window.location.origin}${appUrl(`/b/${battleId}`)}`;
  try {
    await navigator.clipboard.writeText(url);
    showToast('Replay link copied!');
  } catch (_) {
    window.prompt('Copy battle replay link:', url);
  }
}

// --- Unified WASM -> JS Ability Chains Event Handler ---
function handleOnlineDispatch(rawJson) {
  let ev;
  try {
    ev = JSON.parse(rawJson);
  } catch (_) {
    return;
  }
  if (ev.type === 'open_account') {
    renderAccountModal();
    el('account-overlay').classList.remove('hidden');
    return;
  }
  if (ev.type === 'refresh_tower') {
    apiJson('GET', '/api/tower')
      .then(tower => {
        if (!tower || state.loggingOut) return;
        state.tower = tower;
        if (state.activeRun) state.activeRun.towerHeight = tower.height;
        renderCrownPreview();
        if (state.wasmReady && state.wasmMod && typeof state.wasmMod.arena_online_sync_tower === 'function') {
          state.wasmMod.arena_online_sync_tower(JSON.stringify(tower));
        }
      })
      .catch(() => {});
    return;
  }
  if (ev.type === 'copy_replay' && ev.battleId) {
    copyReplayUrl(ev.battleId);
    return;
  }
  if (ev.type === 'open_replay' && ev.battleId) {
    openReplayById(ev.battleId, true);
    return;
  }
  if (ev.type === 'exit_replay') {
    state.initialReplayId = null;
    state.replayActive = false;
    const qs = fixtureParam ? `?fixture=${encodeURIComponent(fixtureParam)}` : '';
    window.history.pushState({}, '', appUrl(`/${qs}`));
    if (state.inGame && state.player && state.activeRun) {
      pushOnlineSyncToWasm();
    } else {
      el('lobby-overlay').classList.remove('hidden');
      renderLobbyAuth();
      refreshMe().catch(() => {});
    }
    return;
  }

  // Authoritative single-in-flight mutation guarded by runId + expectedRevision.
  if (state.mutationInFlight) {
    return;
  }
  state.mutationInFlight = true;
  (async () => {
    try {
      const cur = state.activeRun;
      if (ev.type === 'shop_action') {
        if (!cur) throw new Error('No active run');
        const res = await apiJson('POST', '/api/run/action', {
          runId: cur.id,
          expectedRevision: cur.revision,
          action: ev.action,
        });
        state.activeRun = res.run;
        pushOnlineSyncToWasm();
      } else if (ev.type === 'battle') {
        if (!cur) throw new Error('No active run');
        const res = await apiJson('POST', '/api/run/battle', {
          runId: cur.id,
          expectedRevision: cur.revision,
          kind: ev.kind,
        });
        state.activeRun = res.run;
        if (res.tower) {
          state.tower = res.tower;
          renderCrownPreview();
        }
        pushOnlineSyncToWasm();
      } else if (ev.type === 'settle') {
        if (!cur) throw new Error('No active run');
        const res = await apiJson('POST', '/api/run/settle', {
          runId: cur.id,
          expectedRevision: cur.revision,
          battleId: cur.pendingBattle?.id ?? '',
        });
        state.activeRun = res.run;
        if (res.tower) {
          state.tower = res.tower;
          renderCrownPreview();
        }
        pushOnlineSyncToWasm();
      } else if (ev.type === 'new_run') {
        const res = await apiJson('POST', '/api/run/start', {
          forceNew: true,
          expectedRunId: cur?.id ?? null,
          expectedRevision: cur?.revision ?? null,
        });
        state.activeRun = res.run;
        if (res.tower) {
          state.tower = res.tower;
          renderCrownPreview();
        }
        pushOnlineSyncToWasm();
      }
    } catch (err) {
      if (err.status === 401) {
        recoverToLobby('Your session expired or the Tower was reset. Sign in to start a fresh run.');
        showToast('Session expired — please sign in again');
        await refreshMe().catch(() => {});
        return;
      }
      showToast(err.message || 'Sync error');
      if (state.wasmReady && state.wasmMod) {
        state.wasmMod.arena_online_error(String(err.message || 'Sync error'));
      }
      await refreshMe().catch(() => {});
      if (state.wasmReady && state.wasmMod && state.inGame && state.activeRun) {
        pushOnlineSyncToWasm();
      }
    } finally {
      state.mutationInFlight = false;
    }
  })();
}

globalThis.arenaOnlineDispatch = handleOnlineDispatch;
globalThis.arenaChainsDispatch = handleOnlineDispatch;

// --- True streaming WASM Loader with live progress via TransformStream ---
async function fetchWasmStreamingWithProgress(url) {
  const resp = await fetch(url);
  if (!resp.ok) throw new Error(`Failed to fetch engine (${resp.status})`);
  const total = Number(resp.headers.get('content-length') || 0);
  const fill = el('engine-progress-fill');
  const label = el('engine-progress-label');
  const pctEl = el('engine-progress-pct');

  if (!resp.body || typeof TransformStream === 'undefined') {
    label.textContent = 'Streaming engine…';
    return resp;
  }
  let loaded = 0;
  const meter = new TransformStream({
    transform(chunk, controller) {
      loaded += chunk.byteLength;
      const mb = (loaded / (1024 * 1024)).toFixed(1);
      if (total > 0) {
        const pct = Math.min(99, Math.round((loaded / total) * 100));
        const totalMb = (total / (1024 * 1024)).toFixed(1);
        fill.style.width = `${pct}%`;
        label.textContent = `Streaming engine (${mb} / ${totalMb} MB)`;
        pctEl.textContent = `${pct}%`;
      } else {
        fill.style.width = `${Math.min(90, 20 + loaded / 120000)}%`;
        label.textContent = `Streaming engine (${mb} MB)`;
        pctEl.textContent = '…';
      }
      controller.enqueue(chunk);
    },
  });
  const headers = new Headers(resp.headers);
  if (!headers.get('content-type')?.includes('application/wasm')) {
    headers.set('content-type', 'application/wasm');
  }
  return new Response(resp.body.pipeThrough(meter), {
    status: resp.status,
    statusText: resp.statusText,
    headers,
  });
}

async function bootWasm() {
  const fill = el('engine-progress-fill');
  const label = el('engine-progress-label');
  const pctEl = el('engine-progress-pct');

  if (!document.createElement('canvas').getContext('webgl2')) {
    label.textContent = 'Arena requires WebGL2. Enable hardware acceleration in your browser.';
    pctEl.textContent = 'Error';
    return;
  }

  try {
    const manifest = window.__ARENA_ASSETS__ || { js: './assets/arena.js', wasm: './assets/arena_bg.wasm' };
    const [mod, wasmResp] = await Promise.all([
      import(manifest.js),
      fetchWasmStreamingWithProgress(manifest.wasm),
    ]);
    await mod.default({ module_or_path: wasmResp });
    state.wasmMod = mod;
    state.wasmReady = true;

    globalThis.arenaInspect = {
      loadPreset: i => mod.arena_inspect_load_preset(i),
      loadSummonDemo: () => mod.arena_inspect_load_summon_demo(),
      loadChainPreset: slug => mod.arena_inspect_load_chain_preset(String(slug)),
      openFuse: on => mod.arena_inspect_open_fuse(Boolean(on)),
      seekTime: s => mod.arena_inspect_seek_time(s),
      seekFraction: f => mod.arena_inspect_seek_fraction(f),
      setTuning: name => mod.arena_inspect_set_tuning(String(name)),
      setHud: on => mod.arena_inspect_set_hud(Boolean(on)),
      setConfig: cfg => mod.arena_inspect_set_config(typeof cfg === 'string' ? cfg : JSON.stringify(cfg)),
      runControls: () => JSON.parse(mod.arena_run_controls()),
      enterRun: () => mod.arena_inspect_enter_run(),
      runScenario: name => mod.arena_inspect_run_scenario(String(name)),
      chainsSync: payload => mod.arena_chains_sync(typeof payload === 'string' ? payload : JSON.stringify(payload)),
      state: () => {
        const raw = mod.arena_inspect_state();
        return raw ? JSON.parse(raw) : null;
      },
    };

    fill.style.width = '100%';
    fill.classList.add('ready');
    label.textContent = 'Engine ready';
    pctEl.textContent = '100%';
    renderLobbyAuth();

    if (urlParams.get('mode') === 'sandbox') {
      el('lobby-overlay').classList.add('hidden');
      return;
    }

    if (state.pendingReplay) {
      const battle = state.pendingReplay;
      state.pendingReplay = null;
      state.initialReplayId = null;
      el('lobby-overlay').classList.add('hidden');
      el('replay-banner').classList.add('hidden');
      mod.arena_online_open_replay(JSON.stringify(battle));
      return;
    }

    if (
      state.wantEnter &&
      state.player &&
      state.wantEnter.playerId === state.player.id &&
      state.wantEnter.authEpoch === state.authEpoch
    ) {
      const queued = state.wantEnter;
      state.wantEnter = null;
      await enterGame(queued.forceNew, queued);
    } else {
      state.wantEnter = null;
    }
  } catch (err) {
    console.error(err);
    label.textContent = 'Could not load game engine. Reload to try again.';
    pctEl.textContent = 'Error';
  }
}

// --- Bind UI events ---
el('guest-form').addEventListener('submit', async e => {
  e.preventDefault();
  unlockAudio();
  if (!state.meLoaded || state.player || state.guestSubmitting) return;
  const input = el('guest-username-input');
  const btn = el('guest-enter-btn');
  const username = input.value.trim();
  el('lobby-error').textContent = '';
  if (!username) {
    el('lobby-error').textContent = 'Please choose a username first.';
    return;
  }
  // Acquire submission guard and disable controls synchronously BEFORE any await.
  state.guestSubmitting = true;
  btn.disabled = true;
  input.disabled = true;
  const epoch = ++state.authEpoch;
  try {
    await stopTelegramPoll(true);
    if (state.authEpoch !== epoch || state.player) return;
    const res = await apiJson('POST', '/api/auth/guest', { username });
    if (state.authEpoch !== epoch) return;
    state.player = res.player;
    renderLobbyAuth();
    await enterGame(false);
  } catch (err) {
    if (state.authEpoch === epoch) {
      if (err.status === 409 && /already taken/i.test(err.message)) {
        el('lobby-error').textContent = 'That username is already taken. Returning players must log in with Telegram (guest names cannot be reclaimed after sign-out), or choose a new name.';
      } else {
        el('lobby-error').textContent = err.message;
      }
    }
  } finally {
    state.guestSubmitting = false;
    if (!state.player && state.meLoaded) {
      btn.disabled = false;
      input.disabled = false;
    }
  }
});

el('authed-play-btn').addEventListener('click', () => enterGame(false));
el('authed-fresh-btn').addEventListener('click', () => {
  if (state.activeRun && state.activeRun.run.shop.floor > 1) {
    if (!window.confirm('Abandon your current run and start fresh on Floor 1?')) return;
  }
  enterGame(true);
});

el('lobby-tg-btn').addEventListener('click', () => startTelegramFlow('lobby'));
el('authed-link-tg-btn').addEventListener('click', () => startTelegramFlow('lobby'));
el('lobby-tg-cancel').addEventListener('click', () => stopTelegramPoll(true));
async function performLobbyLogout() {
  if (state.loggingOut) return;
  el('lobby-error').textContent = '';
  el('lobby-logout-confirm')?.classList.add('hidden');
  // Synchronously block entry/refreshes, cancel queued entry, and invalidate in-flight transitions.
  state.loggingOut = true;
  state.wantEnter = null;
  state.authEpoch += 1;
  el('authed-play-btn').disabled = true;
  el('authed-fresh-btn').disabled = true;
  try {
    await stopTelegramPoll(true);
    await apiJson('POST', '/api/auth/logout', {});
    state.authEpoch += 1;
    state.player = null;
    state.activeRun = null;
    state.inGame = false;
    clearStaleClientStorage();
    renderLobbyAuth();
  } catch (err) {
    el('lobby-error').textContent = `Could not log out: ${err.message}`;
  } finally {
    state.loggingOut = false;
    el('authed-play-btn').disabled = false;
    el('authed-fresh-btn').disabled = false;
  }
}

el('lobby-logout-btn').addEventListener('click', () => {
  if (state.loggingOut) return;
  if (state.player && !state.player.telegramLinked) {
    el('lobby-logout-link-tg').classList.toggle('hidden', !state.telegram?.enabled);
    el('lobby-logout-confirm').classList.remove('hidden');
    return;
  }
  performLobbyLogout();
});
el('lobby-logout-cancel').addEventListener('click', () => {
  el('lobby-logout-confirm').classList.add('hidden');
});
el('lobby-logout-link-tg').addEventListener('click', () => {
  el('lobby-logout-confirm').classList.add('hidden');
  startTelegramFlow('lobby');
});
el('lobby-logout-force').addEventListener('click', () => performLobbyLogout());

// Account modal events
el('acct-close-btn').addEventListener('click', () => {
  stopTelegramPoll(true);
  el('account-overlay').classList.add('hidden');
});
el('acct-lobby-btn').addEventListener('click', () => {
  if (state.loggingOut) return;
  stopTelegramPoll(true);
  el('account-overlay').classList.add('hidden');
  refreshMe().catch(() => {});
  el('lobby-overlay').classList.remove('hidden');
});
el('acct-rename-form').addEventListener('submit', async e => {
  e.preventDefault();
  if (state.loggingOut || !state.player) return;
  el('acct-error').textContent = '';
  const epoch = state.authEpoch;
  const username = el('acct-rename-input').value.trim();
  try {
    const res = await apiJson('POST', '/api/auth/rename', { username });
    if (epoch !== state.authEpoch || state.loggingOut) return;
    state.player = res.player;
    renderAccountModal();
    renderLobbyAuth();
    pushOnlineSyncToWasm();
    showToast(`Renamed to ${res.player.username}`);
  } catch (err) {
    if (epoch === state.authEpoch && !state.loggingOut) {
      el('acct-error').textContent = err.message;
    }
  }
});
el('acct-link-tg-btn').addEventListener('click', () => startTelegramFlow('acct'));
el('acct-tg-cancel').addEventListener('click', () => stopTelegramPoll(true));
async function performAccountLogout() {
  if (state.loggingOut) return;
  el('acct-error').textContent = '';
  el('acct-logout-confirm')?.classList.add('hidden');
  state.loggingOut = true;
  state.wantEnter = null;
  state.authEpoch += 1;
  el('authed-play-btn').disabled = true;
  el('authed-fresh-btn').disabled = true;
  el('acct-lobby-btn').disabled = true;
  try {
    await stopTelegramPoll(true);
    await apiJson('POST', '/api/auth/logout', {});
    state.authEpoch += 1;
    state.player = null;
    state.activeRun = null;
    state.inGame = false;
    clearStaleClientStorage();
    el('account-overlay').classList.add('hidden');
    el('lobby-overlay').classList.remove('hidden');
    renderLobbyAuth();
    showToast('Logged out');
  } catch (err) {
    el('acct-error').textContent = `Could not log out: ${err.message}`;
  } finally {
    state.loggingOut = false;
    el('authed-play-btn').disabled = false;
    el('authed-fresh-btn').disabled = false;
    el('acct-lobby-btn').disabled = false;
  }
}

el('acct-logout-btn').addEventListener('click', () => {
  if (state.loggingOut) return;
  if (state.player && !state.player.telegramLinked) {
    el('acct-logout-link-tg').classList.toggle('hidden', !state.telegram?.enabled);
    el('acct-logout-confirm').classList.remove('hidden');
    return;
  }
  performAccountLogout();
});
el('acct-logout-cancel').addEventListener('click', () => {
  el('acct-logout-confirm').classList.add('hidden');
});
el('acct-logout-link-tg').addEventListener('click', () => {
  el('acct-logout-confirm').classList.add('hidden');
  startTelegramFlow('acct');
});
el('acct-logout-force').addEventListener('click', () => performAccountLogout());

window.addEventListener('popstate', () => {
  const rid = detectInitialReplayId();
  if (rid) {
    openReplayById(rid, false);
  } else if (state.replayActive) {
    globalThis.arenaOnlineDispatch(JSON.stringify({ type: 'exit_replay' }));
  }
});

// Boot in parallel: fetch live Tower + session immediately while streaming WASM.
(async () => {
  if (state.initialReplayId) {
    el('auth-card')?.classList.add('hidden');
    el('replay-banner').textContent = 'Loading shared battle replay…';
    el('replay-banner').classList.remove('hidden');
  } else {
    renderLobbyAuth();
  }
  const bootTasks = [
    refreshMe().catch(err => {
      el('lobby-error').textContent = `Server unavailable: ${err.message}`;
    }),
    bootWasm(),
  ];
  if (state.initialReplayId) {
    bootTasks.push(openReplayById(state.initialReplayId, false));
  }
  await Promise.all(bootTasks);
})();
