#!/usr/bin/env node
/**
 * Arena of Ideas — Beat-by-Beat Visual Filmstrip & Contact Sheet Generator
 *
 * Drives the packaged WebGL2 build (`target/arena-web/index.html`) via the
 * deterministic `window.arenaInspect` bridge, captures every key beat (Strike,
 * Wave Cast, Wave Flight, Wave Impact, Death Dissolve, Step-Up, Verdict) at
 * desktop and/or phone viewports, stitches an annotated PNG contact sheet, and
 * emits a self-contained HTML viewer.
 *
 * Usage:
 *   node scripts/battle_filmstrip.mjs --preset missiles --out .scratch/missiles
 *   node scripts/battle_filmstrip.mjs --all --viewport 960x600 --out .scratch/desktop
 *   node scripts/battle_filmstrip.mjs --preset missiles --viewport 390x720 --out .scratch/phone
 *   node scripts/battle_filmstrip.mjs --preset missiles --tuning 2024 --mp4 --out .scratch/2024
 */
import fs from 'node:fs';
import assert from 'node:assert/strict';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);

function loadPlaywright() {
  const candidates = [
    'playwright',
    '/Users/admin/Work/void-vault/control/tools/playwright/node_modules/playwright',
  ];
  for (const mod of candidates) {
    try {
      return require(mod);
    } catch (_) {}
  }
  console.error(
    'Playwright not found. Install playwright or set NODE_PATH to its node_modules directory.'
  );
  process.exit(2);
}

const { chromium } = loadPlaywright();

const PRESETS = [
  'all-heroes',
  'duel',
  'shields',
  'missiles',
  'back-line',
  'amnesia',
  'fusion',
  'summons',
  'multi-target',
  'tier2-fusions',
  'timed-statuses',
  'copy-ritual',
];

const CHAIN_PRESETS = [
  'walk-lethal-plague',
  'reverse-plague-mm',
  'shield-absorb-chain',
  'bone-cannon-rebirth',
  'swap-feast-betray',
];

function parseArgs(argv) {
  const opts = {
    presets: [],
    all: false,
    chains: false,
    tuning: 'default',
    viewport: '960x600',
    out: '.scratch/battle-filmstrip',
    web: path.join(process.env.CARGO_TARGET_DIR || 'target', 'arena-web/index.html'),
    config: null,
    hud: false,
    maxFrames: 14,
    mp4: false,
    fps: 24,
  };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '--preset' || a === '-p') opts.presets.push(argv[++i]);
    else if (a === '--all') opts.all = true;
    else if (a === '--chains') opts.chains = true;
    else if (a === '--tuning') opts.tuning = argv[++i];
    else if (a === '--viewport') opts.viewport = argv[++i];
    else if (a === '--out' || a === '-o') opts.out = argv[++i];
    else if (a === '--web') opts.web = argv[++i];
    else if (a === '--config') opts.config = argv[++i];
    else if (a === '--hud') opts.hud = true;
    else if (a === '--max-frames') opts.maxFrames = Number(argv[++i]);
    else if (a === '--mp4') opts.mp4 = true;
    else if (a === '--fps') opts.fps = Number(argv[++i]);
    else if (a === '--help' || a === '-h') {
      console.log(`Usage: node scripts/battle_filmstrip.mjs [options]
  --preset <slug|0-11>  Preset to capture (constellation, ${PRESETS.join(', ')}; or chain:<slug>: ${CHAIN_PRESETS.join(', ')})
  --all                 Capture all legacy presets
  --chains              Capture all Ability Chains showcase presets
  --tuning <name>       default | 2024 | crisp | heavy | snappy
  --viewport <WxH>      Viewport size (default 960x600; e.g. 390x720)
  --out <dir>           Output directory (default .scratch/battle-filmstrip)
  --web <file>          Path to packaged index.html (default target/arena-web/index.html)
  --config <file>       Optional battle.json override to test without rebuilding
  --hud                 Show Beat Sheet Director HUD in captures
  --max-frames <N>      Max beats per contact sheet (default 14)
  --mp4                 Also render a smooth video using ffmpeg`);
      process.exit(0);
    }
  }
  if (opts.chains) {
    opts.presets.push(...CHAIN_PRESETS.map(slug => `chain:${slug}`));
  }
  if (opts.all) {
    opts.presets.push(...PRESETS);
  }
  if (opts.presets.length === 0) {
    opts.presets = ['missiles'];
  }
  const [w, h] = opts.viewport.split('x').map(Number);
  if (!w || !h) {
    console.error(`Invalid --viewport "${opts.viewport}" (expected WxH)`);
    process.exit(2);
  }
  opts.width = w;
  opts.height = h;
  return opts;
}

function resolvePresetToken(token) {
  const lower = token.toLowerCase();
  if (lower === 'summon-7v5') {
    return { kind: 'summon-7v5', slug: 'summon-7v5' };
  }
  const chainSlug = lower.startsWith('chain:') ? lower.slice(6) : lower;
  if (CHAIN_PRESETS.includes(chainSlug)) {
    return { kind: 'chain', slug: chainSlug };
  }
  if (/^\d+$/.test(token)) {
    const idx = Number(token);
    if (idx >= 0 && idx < PRESETS.length) return { kind: 'preset', index: idx, slug: PRESETS[idx] };
  }
  const idx = PRESETS.indexOf(lower);
  if (idx >= 0) return { kind: 'preset', index: idx, slug: PRESETS[idx] };
  console.error(
    `Unknown preset "${token}". Valid: ${PRESETS.join(', ')}, summon-7v5, or chain:{${CHAIN_PRESETS.join(', ')}}`
  );
  process.exit(2);
}

function selectKeyBeats(beats, total, maxFrames) {
  // Prioritize visually informative beats: StrikeContact, WaveCast, WaveFlight,
  // WaveImpact, DeathDissolve, StepUp, plus Final Verdict!
  const filtered = beats.filter(b => {
    const k = typeof b.kind === 'string' ? b.kind : Object.keys(b.kind)[0];
    return k !== 'Interval';
  });
  let chosen = filtered;
  if (chosen.length > maxFrames - 1) {
    // Always keep Round 0's complete flow, then sample evenly through the rest.
    const r0 = chosen.filter(b => b.round === 0);
    const rest = chosen.filter(b => b.round > 0);
    const budget = Math.max(2, maxFrames - 1 - r0.length);
    const picked = [];
    if (rest.length > 0 && budget > 0) {
      for (let i = 0; i < budget; i++) {
        const idx = Math.floor((i * rest.length) / budget);
        if (!picked.includes(rest[idx])) picked.push(rest[idx]);
      }
    }
    chosen = [...r0.slice(0, maxFrames - 2), ...picked].slice(0, maxFrames - 1);
  }
  const items = chosen.map(b => ({
    label: b.label,
    time: b.focus,
    start: b.start,
    end: b.end,
  }));
  items.push({ label: 'Verdict', time: total, start: total, end: total });
  return items;
}

function buildContactSheet(outDir, frames, cols = 4) {
  const script = `
import json, math, os, sys
from PIL import Image, ImageDraw, ImageFont

out_dir = sys.argv[1]
meta = json.loads(sys.argv[2])
cols = int(sys.argv[3])
if not meta:
    sys.exit(0)

sample = Image.open(os.path.join(out_dir, meta[0]["file"]))
fw, fh = sample.size
# Scale tiles down cleanly so contact sheets stay crisp and fast to inspect.
target_w = 480 if fw >= fh else 300
scale = target_w / fw
tw, th = int(round(fw * scale)), int(round(fh * scale))
header_h = 34
pad = 10
rows = math.ceil(len(meta) / cols)
sheet = Image.new("RGB", (cols * tw + (cols + 1) * pad, rows * (th + header_h) + (rows + 1) * pad), (16, 20, 26))
draw = ImageDraw.Draw(sheet)

for i, item in enumerate(meta):
    r, c = divmod(i, cols)
    x = pad + c * (tw + pad)
    y = pad + r * (th + header_h + pad)
    draw.rectangle([x, y, x + tw, y + header_h], fill=(28, 34, 44))
    title = f"#{i:02d}  {item['label']}  ({item['time']:.2f}s)"
    sub = f"fx:{item['curves']}  txt:{item['texts']}"
    draw.text((x + 8, y + 4), title, fill=(236, 242, 248))
    draw.text((x + 8, y + 18), sub, fill=(140, 178, 170))
    img = Image.open(os.path.join(out_dir, item["file"])).resize((tw, th), Image.Resampling.LANCZOS)
    sheet.paste(img, (x, y + header_h))

sheet.save(os.path.join(out_dir, "contact_sheet.png"))
`;
  const res = spawnSync('python3', ['-c', script, outDir, JSON.stringify(frames), String(cols)], {
    stdio: 'pipe',
    encoding: 'utf8',
  });
  if (res.status !== 0) {
    console.warn('Contact sheet warning (PIL unavailable?):', res.stderr.trim());
    return false;
  }
  return true;
}

function writeHtmlReport(outDir, presetSlug, opts, frames, total) {
  const cards = frames
    .map(
      (f, i) => `
      <figure class="card">
        <figcaption>
          <span class="idx">#${String(i).padStart(2, '0')}</span>
          <strong>${f.label}</strong>
          <span class="meta">${f.time.toFixed(2)}s / ${total.toFixed(2)}s · fx:${f.curves} · txt:${f.texts}</span>
        </figcaption>
        <img src="${f.file}" loading="lazy" alt="${f.label}">
      </figure>`
    )
    .join('\n');
  const html = `<!doctype html>
<html lang="en">
<meta charset="utf-8">
<title>Battle Filmstrip · ${presetSlug}</title>
<style>
  body { margin: 0; padding: 20px; background: #0d1117; color: #e6edf3; font: 14px/1.4 system-ui, sans-serif; }
  h1 { margin: 0 0 6px; font-size: 20px; }
  .sub { color: #8b949e; margin: 0 0 18px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(380px, 1fr)); gap: 14px; }
  .card { margin: 0; background: #161b22; border: 1px solid #30363d; border-radius: 8px; overflow: hidden; }
  .card figcaption { padding: 8px 12px; display: flex; gap: 8px; align-items: baseline; flex-wrap: wrap; background: #1c222b; }
  .idx { color: #70e2cf; font-family: ui-monospace, monospace; font-weight: 600; }
  .meta { color: #8b949e; margin-left: auto; font-size: 12px; font-family: ui-monospace, monospace; }
  .card img { width: 100%; display: block; background: #000; }
</style>
<h1>Battle Filmstrip · ${presetSlug}</h1>
<p class="sub">Tuning: ${opts.tuning} · Viewport: ${opts.width}×${opts.height} · Duration: ${total.toFixed(2)}s · ${frames.length} beats</p>
<div class="grid">${cards}</div>
</html>`;
  fs.writeFileSync(path.join(outDir, 'report.html'), html);
}

// The opt-in review has its own canvas and isolated saves. Drive its actual
// controls. In particular, capture the same Block again after a reverse seek.
async function constellationStrip(opts) {
  const { pathToFileURL } = await import('node:url');
  const dir = path.join(process.env.CARGO_TARGET_DIR || 'target', 'arena-review');
  const out = path.resolve(opts.out);
  fs.mkdirSync(out, { recursive: true });
  const browser = await chromium.launch({
    args:
      process.platform === 'darwin'
        ? ['--use-gl=angle', '--use-angle=metal', '--enable-gpu']
        : ['--enable-unsafe-swiftshader'],
  });
  const page = await browser.newPage({
    viewport: { width: opts.width, height: opts.height },
    hasTouch: opts.width < 800,
  });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  const read = () => page.evaluate(() => arenaReview);
  const frames = [];
  async function load(scene) {
    const file = path.join(dir, scene + '.html');
    if (!fs.existsSync(file)) throw Error('Run ./scripts/arena-review walk first');
    await page.goto(pathToFileURL(file).href);
    await page.waitForFunction(() => window.arenaReview?.battle_view && arenaReview.app_frames > 5);
    return (await read()).battle_view;
  }
  async function settle(n) {
    await page.waitForFunction((k) => arenaReview.app_frames > k + 3, n);
    return (await read()).battle_view;
  }
  async function seek(time) {
    const s = await read();
    const [, l, t, r, b] = s.control_rects.find((c) => c[0] === 'seek');
    const x = l + ((r - l) * time) / s.battle_view.total;
    await page.mouse.click(x, (t + b) / 2);
    return settle(s.app_frames);
  }
  async function capture(label) {
    const s = await read();
    const index = frames.length;
    const file = 'beat_' + String(index).padStart(2, '0') + '.png';
    await page.screenshot({ path: path.join(out, file) });
    frames.push({
      index,
      label,
      time: s.battle_time,
      file,
      curves: s.battle_view.curves,
      texts: s.numbers.length,
      hp: s.battle_view.hp,
      marks: s.battle_view.status_ids,
      actors: s.battle_view.casts,
    });
  }
  try {
    const walk = await load('wound');
    const total = walk.total;
    for (const [label, t] of walk.phases.slice(0, 3)) {
      await seek(t);
      await capture(label);
    }
    for (const [i, label] of ['Wound', 'Shield', 'Grant', 'Absorb', 'Block', 'Impact'].entries()) {
      if (i === 5) {
        await seek(walk.mid_flight.at(-1));
        await capture('Missile');
      }
      await seek(walk.landings[i] + 0.14);
      await capture(label);
    }
    await seek(walk.phases.find(([name]) => name.endsWith('Death'))[1]);
    await capture('Death');
    await seek(walk.landings[4] + 0.14);
    await capture('Seek back to Block');
    const before = frames.find((f) => f.label === 'Block');
    for (const key of ['hp', 'actors', 'marks', 'curves', 'texts']) {
      assert.deepEqual(frames.at(-1)[key], before[key], 'Reverse seek changed ' + key);
    }
    const summon = await load('record-summon');
    await seek(summon.landings[1] + 0.24);
    await capture('Summon');
    const sources = await load('record-sources');
    await seek(sources.focus[1]);
    await capture('Separate grants');
    const crowd = await load('crowd');
    await seek(crowd.landings[1] + 0.14);
    await capture('Four actors');
    assert.equal(frames.at(-1).actors.length, 4);
    assert.equal(frames.find((f) => f.label === 'Separate grants').marks.length, 3);
    assert.ok(frames.find((f) => f.label === 'Missile').curves > 0);
    if (errors.length) throw Error(errors.join('\n'));
    fs.writeFileSync(
      path.join(out, 'manifest.json'),
      JSON.stringify({ preset: 'constellation', total, frames }, null, 2),
    );
    if (!buildContactSheet(out, frames, opts.width < opts.height ? 4 : 3))
      throw Error('Install Pillow for the contact sheet');
    writeHtmlReport(out, 'constellation', opts, frames, total);
    console.log(opts.viewport, path.join(out, 'contact_sheet.png'));
  } finally {
    await browser.close();
  }
}

(async () => {
  const opts = parseArgs(process.argv.slice(2));
  if (opts.presets.length === 1 && opts.presets[0] === 'constellation') return constellationStrip(opts);
  const webPath = path.resolve(opts.web);
  if (!fs.existsSync(webPath)) {
    console.error(`Packaged web build not found at ${webPath}. Run ./game/build-web.sh first.`);
    process.exit(2);
  }
  const configOverride = opts.config ? fs.readFileSync(path.resolve(opts.config), 'utf8') : null;
  const baseOut = path.resolve(opts.out);
  fs.mkdirSync(baseOut, { recursive: true });

  const browser = await chromium.launch({
    args: ['--use-gl=angle', '--use-angle=swiftshader-webgl', '--enable-webgl', '--ignore-gpu-blocklist'],
  });
  const page = await browser.newPage({
    viewport: { width: opts.width, height: opts.height },
  });
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));

  await page.route('https://localhost/battle', route =>
    route.fulfill({
      path: webPath,
      contentType: 'text/html',
      headers: {
        'Content-Security-Policy': 'sandbox allow-scripts allow-popups allow-forms',
      },
    })
  );

  const settle = (n = 4) =>
    page.evaluate(
      k =>
        new Promise(resolve => {
          let c = 0;
          function step() {
            if (++c >= k) resolve();
            else requestAnimationFrame(step);
          }
          requestAnimationFrame(step);
        }),
      n
    );

  await page.goto('https://localhost/battle');
  await page.locator('#loading').waitFor({ state: 'detached' });
  await page.waitForFunction(() => Boolean(globalThis.arenaInspect && globalThis.arenaInspect.state()));
  await settle(6);

  await page.evaluate(
    ({ tuning, hud, cfg }) => {
      globalThis.arenaInspect.setTuning(tuning);
      globalThis.arenaInspect.setHud(hud);
      if (cfg) globalThis.arenaInspect.setConfig(cfg);
    },
    { tuning: opts.tuning, hud: opts.hud, cfg: configOverride }
  );
  await settle(4);

  for (const token of opts.presets) {
    const resolved = resolvePresetToken(token);
    const slug = resolved.slug;
    const presetDir = opts.presets.length > 1 ? path.join(baseOut, slug) : baseOut;
    fs.mkdirSync(presetDir, { recursive: true });

    if (resolved.kind === 'summon-7v5') {
      await page.evaluate(() => globalThis.arenaInspect.loadSummonDemo());
    } else if (resolved.kind === 'chain') {
      await page.evaluate(s => globalThis.arenaInspect.loadChainPreset(s), resolved.slug);
    } else {
      await page.evaluate(i => globalThis.arenaInspect.loadPreset(i), resolved.index);
    }
    await settle(6);
    const initial = await page.evaluate(() => globalThis.arenaInspect.state());
    const keyBeats = selectKeyBeats(initial.beats, initial.total, opts.maxFrames);

    const manifest = [];
    for (let i = 0; i < keyBeats.length; i++) {
      const b = keyBeats[i];
      await page.evaluate(t => globalThis.arenaInspect.seekTime(t), b.time);
      await settle(4);
      const st = await page.evaluate(() => globalThis.arenaInspect.state());
      const safe = b.label.toLowerCase().replace(/[^a-z0-9]+/g, '_').replace(/^_|_$/g, '');
      const file = `beat_${String(i).padStart(2, '0')}_${safe}.png`;
      await page.screenshot({ path: path.join(presetDir, file) });
      manifest.push({
        index: i,
        label: b.label,
        time: b.time,
        file,
        curves: st.curves ? st.curves.length : 0,
        texts: st.texts ? st.texts.length : 0,
      });
    }

    fs.writeFileSync(
      path.join(presetDir, 'manifest.json'),
      JSON.stringify({ preset: slug, tuning: opts.tuning, total: initial.total, frames: manifest }, null, 2)
    );
    const cols = opts.width < opts.height ? 4 : 3;
    const madeSheet = buildContactSheet(presetDir, manifest, cols);
    writeHtmlReport(presetDir, slug, opts, manifest, initial.total);

    if (opts.mp4 && initial.total > 0) {
      const videoDir = path.join(presetDir, '_video_frames');
      fs.mkdirSync(videoDir, { recursive: true });
      const totalFrames = Math.max(1, Math.ceil(initial.total * opts.fps));
      for (let f = 0; f <= totalFrames; f++) {
        const t = Math.min(initial.total, f / opts.fps);
        await page.evaluate(sec => globalThis.arenaInspect.seekTime(sec), t);
        await settle(2);
        await page.screenshot({
          path: path.join(videoDir, `frame_${String(f).padStart(4, '0')}.png`),
        });
      }
      spawnSync(
        'ffmpeg',
        [
          '-y',
          '-framerate',
          String(opts.fps),
          '-i',
          path.join(videoDir, 'frame_%04d.png'),
          '-c:v',
          'libx264',
          '-pix_fmt',
          'yuv420p',
          path.join(presetDir, `${slug}.mp4`),
        ],
        { stdio: 'pipe' }
      );
      fs.rmSync(videoDir, { recursive: true, force: true });
    }

    console.log(
      `Captured ${slug}: ${manifest.length} beats (${initial.total.toFixed(2)}s)` +
        (madeSheet ? ` -> ${path.join(presetDir, 'contact_sheet.png')}` : '')
    );
  }

  await browser.close();
  if (errors.length > 0) {
    console.error('Page errors:', errors);
    process.exit(1);
  }
})();
