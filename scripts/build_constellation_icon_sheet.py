#!/usr/bin/env python3
"""Generate a self-contained, responsive desktop/phone HTML Constellation Icon Sheet
from the checked-in licensed Game-icons.net SVGs and credits.json."""
from __future__ import annotations

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ASSET_DIR = ROOT / "game/assets/icons/constellation"
CREDITS_JSON = ASSET_DIR / "credits.json"
OUT_HTML = ASSET_DIR / "sheet.html"

STUDY_COLORS = {
    # Triggers share gold in the study
    "strike": "#f5d28e",
    "hurt": "#f5d28e",
    "wound": "#f5d28e",
    "death": "#f5d28e",
    "falls": "#f5d28e",
    "slain": "#f5d28e",
    "join": "#f5d28e",
    "arrive": "#f5d28e",
    "move": "#f5d28e",
    "shatter": "#f5d28e",
    "blood": "#f5d28e",
    "recovery": "#f5d28e",
    # Abilities
    "shield": "#ffe294",
    "silence": "#c6a2ff",
    "expose": "#ff9088",
    "curse": "#c6a2ff",
    "plague": "#b5de78",
    "summon": "#7cede8",
    "revive": "#68e1bc",
    "shot": "#77ceff",
    "bone": "#ffac76",
    "bomb": "#ff9088",
    "swap": "#c6a2ff",
    "betray": "#ff9088",
    "feast": "#ffac76",
    "thorn": "#ff9088",
    "heal": "#68e1bc",
}


def build_sheet() -> None:
    manifest = json.loads(CREDITS_JSON.read_text(encoding="utf-8"))
    payload_icons = []
    for ic in manifest["icons"]:
        k = ic["key"]
        reg_svg = (ASSET_DIR / "svg" / f"{k}.svg").read_text(encoding="utf-8").strip()
        small_svg = (ASSET_DIR / "small" / f"{k}.svg").read_text(encoding="utf-8").strip()
        payload_icons.append(
            {
                "key": k,
                "kind": ic["kind"],
                "name": ic["name"],
                "walk_subset": ic["walk_subset"],
                "title": ic["title"],
                "creator": ic["creator"],
                "source_url": ic["source_url"],
                "license": ic["license"],
                "license_url": ic["license_url"],
                "changes": ic["changes"],
                "hue": STUDY_COLORS.get(k, "#f5d28e"),
                "svg": reg_svg,
                "small_svg": small_svg,
            }
        )

    data = {
        "library": manifest["library"],
        "source": manifest["source"],
        "license_notice": manifest["license_notice"],
        "icons": payload_icons,
        "replaced": manifest.get("replaced_candidates", []),
    }
    data_json = json.dumps(data, ensure_ascii=False).replace("</", "<\\/")

    html = f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Arena of Ideas · Constellation Icon Library (27)</title>
<style>
*{{box-sizing:border-box}}
:root{{
  --bg:#090d16; --panel:#111826; --card:#162033; --border:#2a374e;
  --text:#eef3fb; --muted:#9fb0c9; --gold:#f5d28e; --mint:#68e1bc;
  --mono:#e6edf8; --ink-dark:#08101d; --node-bg:#0f1826;
}}
body{{margin:0;background:var(--bg);color:var(--text);font:14px/1.45 system-ui,-apple-system,sans-serif;color-scheme:dark}}
main{{max-width:1040px;margin:0 auto;padding:12px}}
header{{background:var(--panel);border:1px solid var(--border);border-radius:12px;padding:12px 14px;margin-bottom:12px}}
h1{{margin:0 0 4px;font-size:18px;color:var(--gold);font-weight:650}}
.sub{{margin:0;color:var(--muted);font-size:12.5px}}
.bar{{display:flex;flex-wrap:wrap;gap:6px;margin-top:10px;align-items:center}}
button{{
  background:#1c2638;color:var(--text);border:1px solid #35455f;border-radius:8px;
  padding:6px 10px;font:inherit;font-size:12.5px;cursor:pointer;min-height:34px;touch-action:manipulation
}}
button:hover{{border-color:var(--gold)}}
button[aria-pressed=true]{{background:#2e2a23;border-color:var(--gold);color:#fff2d1;font-weight:600}}
.sep{{flex:1}}
.section-head{{display:flex;align-items:baseline;justify-content:space-between;gap:8px;margin:14px 2px 8px;flex-wrap:wrap}}
.section-head h2{{margin:0;font-size:14px;letter-spacing:.7px;text-transform:uppercase;color:var(--gold)}}
.section-head span{{font-size:12px;color:var(--muted)}}
.grid{{display:grid;grid-template-columns:repeat(auto-fill,minmax(308px,1fr));gap:8px}}
.card{{
  background:var(--panel);border:1px solid var(--border);border-radius:10px;padding:10px 11px;
  display:flex;flex-direction:column;gap:8px
}}
.card.walk{{border-color:#536a86}}
.card-top{{display:flex;align-items:center;justify-content:space-between;gap:6px;min-height:20px}}
.card-title{{font-weight:650;font-size:14px}}
.badge{{font-size:10.5px;padding:2px 6px;border-radius:99px;border:1px solid #3c4d69;color:var(--muted);white-space:nowrap}}
.badge.walk{{border-color:#68e1bc88;color:var(--mint)}}
.meta{{font-size:11.5px;color:var(--muted)}}
.meta a{{color:#9bc5f2;text-decoration:none}}
.meta a:hover{{text-decoration:underline}}
.samples{{display:flex;align-items:flex-end;gap:10px;flex-wrap:wrap}}
.sample{{display:flex;flex-direction:column;align-items:center;gap:4px}}
.sample small{{font-size:10px;color:var(--muted)}}
.frame{{
  display:grid;place-items:center;position:relative;flex-shrink:0;
  border:1.5px solid var(--c);background:var(--node-bg);color:var(--c)
}}
.frame.circle{{border-radius:50%}}
.frame.diamond{{border-radius:4px;transform:rotate(45deg)}}
.frame.diamond > svg{{transform:rotate(-45deg)}}
.frame.inv{{background:var(--c);color:var(--ink-dark);border-color:var(--c)}}
.frame svg{{display:block;width:var(--g);height:var(--g)}}
body.hide-labels .hideable{{visibility:hidden}}
.panel{{background:var(--panel);border:1px solid var(--border);border-radius:12px;padding:12px;margin-bottom:12px}}
.shared-grid{{display:grid;grid-template-columns:repeat(auto-fill,minmax(220px,1fr));gap:10px;margin-top:8px}}
.shared-group{{background:var(--card);border:1px solid var(--border);border-radius:9px;padding:8px 10px}}
.shared-group h3{{margin:0 0 8px;font-size:12px;color:var(--muted);font-weight:600}}
.shared-row{{display:flex;flex-wrap:wrap;gap:10px;align-items:flex-end}}
.shared-item{{display:flex;flex-direction:column;align-items:center;gap:4px;min-width:52px}}
.shared-item span{{font-size:10.5px;color:var(--muted)}}
.scale-wells{{display:flex;flex-wrap:wrap;gap:14px;justify-content:space-around;margin-top:12px;align-items:flex-start}}
.well-wrap{{text-align:center}}
.well-wrap b{{display:block;margin-bottom:5px;font-size:12.5px}}
.well-wrap .stress-warn{{display:block;font-size:10.5px;color:#ff9088;margin-top:2px}}
.well{{
  background:#0a101a;border:1px dotted #4f657c;border-radius:8px;padding:4px 2px;
  display:flex;flex-direction:column;align-items:center;justify-content:center;gap:6px;margin:0 auto
}}
.well > svg{{display:block;max-width:100%;height:auto;overflow:visible}}
.scale-wells .well > svg{{width:100%;height:auto}}
.status-strip{{display:flex;flex-wrap:wrap;gap:10px;justify-content:center;margin-top:10px}}
.unit-col{{background:#0a101a;border:1px solid var(--border);border-radius:10px;padding:8px 6px;min-width:118px;max-width:136px;flex:1 1 118px;text-align:center}}
.unit-col h4{{margin:0 0 6px;font-size:12px;color:var(--gold)}}
.status-chip{{background:#121b2c;border:1px solid #30415c;border-radius:8px;padding:5px 4px;margin-top:6px;display:flex;flex-direction:column;align-items:center;gap:3px}}
.status-chip > svg{{max-width:100%;height:auto}}
.status-chip small{{font-size:10.5px;color:#c9d6ea}}
table{{width:100%;border-collapse:collapse;font-size:12px}}
th,td{{border-bottom:1px solid var(--border);padding:7px 6px;text-align:left;vertical-align:top}}
th{{color:var(--gold);font-weight:600;position:sticky;top:0;background:var(--panel)}}
td a{{color:#9bc5f2}}
.table-wrap{{overflow-x:auto}}
pre.credits-box{{
  background:#0a101a;border:1px solid var(--border);border-radius:8px;padding:10px;
  font:11.5px/1.5 ui-monospace,SFMono-Regular,Menlo,monospace;white-space:pre-wrap;overflow-wrap:anywhere;color:#d6e1f2
}}
.rep-card{{background:var(--card);border:1px solid var(--border);border-radius:9px;padding:10px 12px;margin-bottom:8px}}
.rep-card b{{color:var(--gold)}}
[hidden]{{display:none!important}}
@media(max-width:440px){{
  main{{padding:8px}}
  header{{padding:10px}}
  h1{{font-size:16px}}
  .grid{{grid-template-columns:1fr}}
  .shared-grid{{grid-template-columns:1fr}}
  button{{padding:5px 8px;font-size:12px}}
}}
</style>
</head>
<body>
<main>
  <header>
    <h1>Arena of Ideas · Constellation Icon Library (27)</h1>
    <p class="sub">12 triggers + 15 abilities · Individually selected Game-icons.net SVGs (CC BY 3.0 / CC0) · No generated icons · Small-size variants from the same sources</p>
    <div class="bar" role="toolbar" aria-label="Sheet views and test modes">
      <button id="tab-all" aria-pressed="true">All 27</button>
      <button id="tab-scale" aria-pressed="false">Walk &amp; Scale</button>
      <button id="tab-replaced" aria-pressed="false">Replaced</button>
      <button id="tab-credits" aria-pressed="false">Credits</button>
      <span class="sep"></span>
      <button id="toggle-hue" aria-pressed="true" title="Test silhouettes strictly without hue">No hue</button>
      <button id="toggle-labels" aria-pressed="false" title="Hide all names, keys, titles, and hover tooltips for blind silhouette testing">Hide labels</button>
      <button id="toggle-variant" aria-pressed="true" title="Toggle between tight-cropped small variant and regular 8%-padded SVG at small sizes">Small variant</button>
    </div>
  </header>

  <section id="view-all">
    <div class="panel">
      <div class="section-head" style="margin-top:0">
        <h2>Shared-Hue &amp; Monochrome Separation Check (True 16 px Glyph)</h2>
        <span>Verify shape alone separates siblings in identical hue and monochrome, dark &amp; inverted</span>
      </div>
      <div class="shared-grid" id="shared-checks"></div>
    </div>

    <div class="section-head">
      <h2>12 Triggers (Diamond Frame)</h2>
      <span>True glyph sizes: 30 px large · 18 px compact · 16 px dark &amp; inv · 14 px stress dark &amp; inv</span>
    </div>
    <div class="grid" id="grid-triggers"></div>

    <div class="section-head">
      <h2>15 Abilities (Circle Frame)</h2>
      <span>True glyph sizes: 30 px large · 18 px compact · 16 px dark &amp; inv · 14 px stress dark &amp; inv</span>
    </div>
    <div class="grid" id="grid-abilities"></div>
  </section>

  <section id="view-scale" hidden>
    <div class="panel">
      <div class="bar" style="margin-top:0">
        <button id="scale-3col" aria-pressed="true">3 columns (Shield counter walk)</button>
        <button id="scale-5col" aria-pressed="false">5 columns (Stress test)</button>
      </div>
      <p class="sub" style="margin-top:8px" id="scale-caption"></p>
      <div class="well" style="width:100%;max-width:440px;margin-top:10px;padding:12px" id="scale-large"></div>
      <div class="scale-wells" id="scale-wells"></div>
    </div>

    <div class="panel">
      <div class="section-head" style="margin-top:0">
        <h2>Battle Block Beat · Under-Unit Remaining Statuses (320–390 px phone stress)</h2>
        <span id="battle-subtitle">Full owner build on Support, separate Shield 1 &amp; Thorns 1 on Ally, Expose 1 on Attacker</span>
      </div>
      <div class="status-strip" id="battle-strip"></div>
    </div>
  </section>

  <section id="view-replaced" hidden>
    <div class="panel">
      <div class="section-head" style="margin-top:0">
        <h2>Tested and Replaced Candidates</h2>
        <span>Failed actual-size monochrome silhouette checks; replaced with licensed Game-icons.net alternatives</span>
      </div>
      <div id="replaced-list"></div>
    </div>
  </section>

  <section id="view-credits" hidden>
    <div class="panel">
      <div class="section-head" style="margin-top:0">
        <h2>Attribution Table (CC BY 3.0 / CC0)</h2>
        <span id="credits-count"></span>
      </div>
      <p class="sub" style="margin-bottom:10px" id="credits-notice"></p>
      <div class="table-wrap">
        <table>
          <thead>
            <tr><th>Key</th><th>Name</th><th>Icon Title</th><th>Creator</th><th>License</th><th>Changes</th></tr>
          </thead>
          <tbody id="credits-tbody"></tbody>
        </table>
      </div>
    </div>
    <div class="panel">
      <div class="section-head" style="margin-top:0">
        <h2>In-Game Credits Block (shared with Rust arena::constellation_icons)</h2>
        <span>Exact same credits.json source</span>
      </div>
      <pre class="credits-box" id="in-game-credits"></pre>
    </div>
  </section>
</main>
<script>
const DATA = {data_json};
const BY_KEY = Object.fromEntries(DATA.icons.map(i => [i.key, i]));

let noHue = true;
let hideLabels = false;
let useSmallVariant = true;
let wideScale = false;

const colorFor = (ic) => noHue ? '#e6edf8' : ic.hue;
const svgFor = (ic, small) => (small && useSmallVariant) ? ic.small_svg : ic.svg;

// Render true glyphPx for BOTH triggers and abilities; size the rotated diamond frame
// so the glyph never shrinks below its advertised pixel size.
function frameHtml(ic, circleBoxPx, glyphPx, inverted, small) {{
  const isTrigger = ic.kind === 'trigger';
  const shape = isTrigger ? 'diamond' : 'circle';
  const outer = isTrigger ? Math.round(glyphPx * 1.38) : circleBoxPx;
  const margin = isTrigger ? Math.max(4, Math.round(outer * 0.22)) : 0;
  const c = colorFor(ic);
  const titleAttr = hideLabels ? '' : ` title="${{ic.name}} (${{glyphPx}}px glyph)"`;
  const marginStyle = isTrigger ? `margin:${{margin}}px;` : '';
  return `<div class="frame ${{shape}}${{inverted ? ' inv' : ''}}" style="width:${{outer}}px;height:${{outer}}px;${{marginStyle}}--g:${{glyphPx}}px;--c:${{c}}"${{titleAttr}}>${{svgFor(ic, small)}}</div>`;
}}

function renderSharedChecks() {{
  const groups = [
    {{ label: 'Shared Red (Thorns · Expose · Bomb · Betray)', blind: 'Shared Red (4)', keys: ['thorn', 'expose', 'bomb', 'betray'] }},
    {{ label: 'Walk Subset (7 icons)', blind: 'Walk Subset (7)', keys: ['strike', 'wound', 'shield', 'thorn', 'heal', 'expose', 'shot'] }},
    {{ label: 'Shared Mint (Heal · Revive)', blind: 'Shared Mint (2)', keys: ['heal', 'revive'] }},
    {{ label: 'Shared Violet (Silence · Curse · Swap)', blind: 'Shared Violet (3)', keys: ['silence', 'curse', 'swap'] }},
    {{ label: 'Shared Orange (Bone Cannon · Feast)', blind: 'Shared Orange (2)', keys: ['bone', 'feast'] }},
    {{ label: 'Gold Triggers A (Combat & Death)', blind: 'Triggers Group A (8)', keys: ['strike', 'hurt', 'wound', 'death', 'falls', 'slain', 'shatter', 'blood'] }},
    {{ label: 'Gold Triggers B (Summon, Move & Support)', blind: 'Triggers Group B (4)', keys: ['join', 'arrive', 'move', 'recovery'] }},
  ];
  document.getElementById('shared-checks').innerHTML = groups.map(g => `
    <div class="shared-group">
      <h3>${{hideLabels ? g.blind : g.label}}</h3>
      <div class="shared-row">
        ${{g.keys.map(k => {{
          const ic = BY_KEY[k];
          return `<div class="shared-item">
            <div style="display:flex;gap:4px;align-items:center">
              ${{frameHtml(ic, 22, 16, false, true)}}
              ${{frameHtml(ic, 22, 16, true, true)}}
            </div>
            <span class="hideable">${{ic.name}}</span>
          </div>`;
        }}).join('')}}
      </div>
    </div>
  `).join('');
}}

function renderCards(kind, targetId) {{
  const items = DATA.icons.filter(i => i.kind === kind);
  document.getElementById(targetId).innerHTML = items.map((ic, idx) => `
    <article class="card${{ic.walk_subset ? ' walk' : ''}}" data-index="${{idx + 1}}">
      <div class="card-top">
        <span class="card-title">${{hideLabels ? `#${{idx + 1}}` : ic.name}}</span>
        <span class="badge${{ic.walk_subset ? ' walk' : ''}} hideable">${{ic.walk_subset ? 'Walk · ' : ''}}${{ic.key}}</span>
      </div>
      <div class="samples">
        <div class="sample">${{frameHtml(ic, 44, 30, false, false)}}<small>30px</small></div>
        <div class="sample">${{frameHtml(ic, 26, 18, false, true)}}<small>18px</small></div>
        <div class="sample">${{frameHtml(ic, 22, 16, false, true)}}<small>16px</small></div>
        <div class="sample">${{frameHtml(ic, 22, 16, true, true)}}<small>16 inv</small></div>
        <div class="sample">${{frameHtml(ic, 20, 14, false, true)}}<small>14px</small></div>
        <div class="sample">${{frameHtml(ic, 20, 14, true, true)}}<small>14 inv</small></div>
      </div>
      <div class="meta hideable">
        <a href="${{ic.source_url}}" target="_blank" rel="noopener">${{ic.title}}</a> by ${{ic.creator}} ·
        <a href="${{ic.license_url}}" target="_blank" rel="noopener">${{ic.license}}</a>
      </div>
    </article>
  `).join('');
}}

function extractInnerSvg(svgText) {{
  const vb = (svgText.match(/viewBox="([^"]+)"/) || [, '0 0 512 512'])[1];
  const stroke = (svgText.match(/stroke-width="([^"]+)"/) || [, null])[1];
  const inner = svgText.replace(/^<svg[^>]*>/, '').replace(/<\\/svg>\\s*$/, '');
  return {{ vb, stroke, inner }};
}}

function constellationSvg(nodes, large, statusRoot, activeKeys, fluid=false) {{
  const xs = nodes.map(n => n.x), ys = nodes.map(n => n.y);
  const minX = Math.min(...xs), maxX = Math.max(...xs);
  const minY = Math.min(...ys), maxY = Math.max(...ys);
  const sx = large ? 96 : 32, sy = large ? 82 : 30;
  const wx = large ? 96 : 30, wy = large ? 76 : 28;
  const W = (maxX - minX) * sx + wx;
  const H = (maxY - minY) * sy + wy;
  const X = n => (n.x - minX) * sx + wx / 2;
  const Y = n => (n.y - minY) * sy + wy / 2 - (large ? 7 : 0);
  const r = large ? 20 : 11;
  const glyphSize = large ? 26 : 15;
  let body = '';
  for (let i = 1; i < nodes.length; i++) {{
    const n = nodes[i], a = nodes[n.p];
    const dx = X(n) - X(a), dy = Y(n) - Y(a), dist = Math.hypot(dx, dy);
    const ang = Math.atan2(dy, dx) * 180 / Math.PI;
    const gap = large ? 24 : 12;
    const start = gap + (large && dy > 0 ? 15 : 0);
    const tip = dist - gap - (large && dy < 0 ? 15 : 0);
    const c = activeKeys.includes(n.k) ? colorFor(BY_KEY[n.k]) : '#8e9eb9';
    body += `<g transform="translate(${{X(a)}} ${{Y(a)}}) rotate(${{ang}})"><path stroke="${{c}}" stroke-width="${{large ? 2 : 1.5}}" d="M${{start}} 0H${{tip}}"/><path fill="${{c}}" d="M${{tip}} 0l-${{large ? '7 -4v8' : '4 -2.6v5.2'}}Z"/></g>`;
  }}
  nodes.forEach((n, i) => {{
    const ic = BY_KEY[n.k];
    const c = colorFor(ic);
    const lit = activeKeys.includes(n.k);
    const isTrigger = !i && !statusRoot;
    const inv = (!i && statusRoot) || lit;
    const dr = r + 3;
    const framePath = isTrigger
      ? `M0 -${{dr}}L${{dr}} 0L0 ${{dr}}L-${{dr}} 0Z`
      : `M-${{r}} 0a${{r}} ${{r}} 0 1 0 ${{r * 2}} 0a${{r}} ${{r}} 0 1 0 -${{r * 2}} 0`;
    const parsed = extractInnerSvg(svgFor(ic, !large));
    const fg = inv ? '#08101d' : c;
    const strokeAttr = parsed.stroke ? ` stroke="${{fg}}" stroke-width="${{parsed.stroke}}" stroke-linejoin="round" stroke-linecap="round" paint-order="stroke fill"` : '';
    const innerColored = parsed.inner.replace(/currentColor/g, fg);
    body += `<g transform="translate(${{X(n)}} ${{Y(n)}})">`;
    if (lit) body += `<circle r="${{r + 3}}" fill="${{c}}" opacity=".24"/>`;
    body += `<path d="${{framePath}}" stroke="${{c}}" stroke-width="${{inv ? 1.8 : 1.35}}" fill="${{inv ? c : '#0f1826'}}"/>`;
    body += `<svg x="${{-glyphSize/2}}" y="${{-glyphSize/2}}" width="${{glyphSize}}" height="${{glyphSize}}" viewBox="${{parsed.vb}}" fill="${{fg}}"${{strokeAttr}}>${{innerColored}}</svg>`;
    if (large && !hideLabels) {{
      body += `<text y="34" font-size="12.5" font-weight="600" text-anchor="middle" fill="${{c}}">${{ic.name}}${{n.amt ? ' ' + n.amt : ''}}</text>`;
    }}
    body += `</g>`;
  }});
  const dims = fluid ? '' : ` width="${{W}}" height="${{H}}"`;
  return {{
    svg: `<svg role="img" aria-label="Constellation graph" viewBox="0 0 ${{W}} ${{H}}"${{dims}}>${{body}}</svg>`,
    W, H, nodeDia: r * 2, glyphSize
  }};
}}

function renderScale() {{
  const walk3 = [
    {{k:'wound', x:0, y:0}},
    {{k:'shield', p:0, x:1, y:0, amt:2}},
    {{k:'thorn', p:1, x:1, y:-1, amt:1}},
    {{k:'heal', p:1, x:1, y:1, amt:1}},
    {{k:'expose', p:1, x:2, y:0, amt:1}},
    {{k:'shot', p:4, x:2, y:-1, amt:2}},
  ];
  const stress5 = [
    {{k:'wound', x:0, y:0}},
    {{k:'shot', p:0, x:-1, y:0, amt:2}},
    {{k:'expose', p:1, x:-1, y:-1, amt:1}},
    {{k:'shield', p:0, x:1, y:0, amt:2}},
    {{k:'thorn', p:3, x:2, y:0, amt:1}},
    {{k:'heal', p:4, x:3, y:0, amt:1}},
  ];
  const nodes = wideScale ? stress5 : walk3;
  document.getElementById('scale-3col').textContent = hideLabels ? '3 columns (Walk layout)' : '3 columns (Shield counter walk)';
  document.getElementById('battle-subtitle').textContent = hideLabels
    ? 'Full owner build on Support; separate remaining statuses on Ally and Attacker'
    : 'Full owner build on Support, separate Shield 1 & Thorns 1 on Ally, Expose 1 on Attacker';
  document.getElementById('scale-caption').textContent = hideLabels
    ? (wideScale
      ? 'Five-column stress layout. Captions report actual rendered node diameter and inner glyph px.'
      : 'Three-column walk layout. Captions report actual rendered node diameter and inner glyph px.')
    : (wideScale
      ? 'Five columns (wound L0shot U1expose R0shield R3thorn R4heal). Captions report actual rendered node diameter and inner glyph px.'
      : 'Three columns (Shield counter walk: wound R0shield U1thorn D1heal R1expose U4shot). Captions report actual rendered node diameter and inner glyph px.');
  document.getElementById('scale-large').innerHTML = constellationSvg(nodes, true, false, ['heal', 'expose']).svg;
  document.getElementById('scale-wells').innerHTML = [66, 96, 132].map(w => {{
    const built = constellationSvg(nodes, false, false, ['heal', 'expose'], true);
    // Container border (2px) + horizontal padding (4px) = 6px chrome
    const innerW = w - 6;
    const scale = innerW / built.W;
    const renderedNode = (built.nodeDia * scale).toFixed(1);
    const renderedGlyph = (built.glyphSize * scale).toFixed(1);
    const belowMin = Number(renderedGlyph) < 10.0;
    return `<div class="well-wrap">
      <b>${{w}} px container</b>
      <div class="well" style="width:${{w}}px">${{built.svg}}</div>
      <small style="color:var(--muted)">node ${{renderedNode}} px · glyph ${{renderedGlyph}} px</small>
      ${{belowMin ? '<span class="stress-warn">Below 10 px glyph floor (stress limit)</span>' : ''}}
    </div>`;
  }}).join('');

  // Battle block beat under-unit remaining statuses
  const shieldRem = [
    {{k:'shield', x:0, y:0, amt:1}},
    {{k:'heal', p:0, x:0, y:1, amt:1}},
    {{k:'expose', p:0, x:1, y:0, amt:1}},
    {{k:'shot', p:2, x:1, y:-1, amt:2}},
  ];
  const thornRem = [{{k:'thorn', x:0, y:0, amt:1}}];
  const exposeRem = [{{k:'expose', x:0, y:0, amt:1}}];
  document.getElementById('battle-strip').innerHTML = `
    <div class="unit-col">
      <h4>Support</h4>
      <div class="status-chip">${{constellationSvg(walk3, false, false, ['heal','expose'], false).svg}}<small class="hideable">Ally Hurt</small></div>
    </div>
    <div class="unit-col">
      <h4>Front ally</h4>
      <div class="status-chip">${{constellationSvg(shieldRem, false, true, ['heal','expose'], false).svg}}<small class="hideable">Shield 1</small></div>
      <div class="status-chip">${{constellationSvg(thornRem, false, true, [], false).svg}}<small class="hideable">Thorns 1</small></div>
    </div>
    <div class="unit-col">
      <h4>Attacker</h4>
      <div class="status-chip">${{constellationSvg(exposeRem, false, true, ['expose'], false).svg}}<small class="hideable">Expose 1</small></div>
    </div>
  `;
}}

function renderReplaced() {{
  document.getElementById('tab-replaced').textContent = `Replaced (${{DATA.replaced.length}})`;
  document.getElementById('replaced-list').innerHTML = DATA.replaced.map(r => {{
    const cur = BY_KEY[r.key];
    return `<div class="rep-card">
      <b>${{cur.name}} (<code>${{r.key}}</code>)</b>:
      Rejected <a href="${{r.rejected_source_url}}" target="_blank" rel="noopener" style="color:#ff9088">${{r.rejected_title}}</a> by ${{r.rejected_creator}}
      &rarr; Current: <a href="${{cur.source_url}}" target="_blank" rel="noopener" style="color:var(--mint)">${{cur.title}}</a> by ${{cur.creator}}.
      <div class="meta" style="margin-top:4px">${{r.reason}}</div>
    </div>`;
  }}).join('');
}}

function renderCredits() {{
  document.getElementById('credits-count').textContent = `${{DATA.icons.length}} icons verified`;
  document.getElementById('credits-notice').textContent = DATA.license_notice;
  document.getElementById('credits-tbody').innerHTML = DATA.icons.map(ic => `
    <tr>
      <td><code>${{ic.key}}</code></td>
      <td>${{ic.name}}</td>
      <td><a href="${{ic.source_url}}" target="_blank" rel="noopener">${{ic.title}}</a></td>
      <td>${{ic.creator}}</td>
      <td><a href="${{ic.license_url}}" target="_blank" rel="noopener">${{ic.license}}</a></td>
      <td>${{ic.changes}}</td>
    </tr>
  `).join('');
  const lines = [
    `${{DATA.library}} (${{DATA.source}})`,
    DATA.license_notice,
    '',
    ...DATA.icons.map(ic => `${{ic.name}} — "${{ic.title}}" by ${{ic.creator}} (${{ic.license}}, ${{ic.license_url}}) — ${{ic.source_url}} — Changes: ${{ic.changes}}`),
  ];
  document.getElementById('in-game-credits').textContent = lines.join('\\n');
}}

function renderAll() {{
  document.body.classList.toggle('hide-labels', hideLabels);
  renderSharedChecks();
  renderCards('trigger', 'grid-triggers');
  renderCards('ability', 'grid-abilities');
  renderScale();
  renderReplaced();
  renderCredits();
}}

const tabs = ['all', 'scale', 'replaced', 'credits'];
function selectTab(name) {{
  for (const t of tabs) {{
    document.getElementById('tab-' + t).setAttribute('aria-pressed', String(t === name));
    document.getElementById('view-' + t).hidden = t !== name;
  }}
}}
for (const t of tabs) document.getElementById('tab-' + t).onclick = () => selectTab(t);

document.getElementById('toggle-hue').onclick = (e) => {{
  noHue = !noHue;
  e.target.setAttribute('aria-pressed', String(noHue));
  renderAll();
}};
document.getElementById('toggle-labels').onclick = (e) => {{
  hideLabels = !hideLabels;
  e.target.setAttribute('aria-pressed', String(hideLabels));
  renderAll();
}};
document.getElementById('toggle-variant').onclick = (e) => {{
  useSmallVariant = !useSmallVariant;
  e.target.setAttribute('aria-pressed', String(useSmallVariant));
  renderAll();
}};
document.getElementById('scale-3col').onclick = () => {{
  wideScale = false;
  document.getElementById('scale-3col').setAttribute('aria-pressed', 'true');
  document.getElementById('scale-5col').setAttribute('aria-pressed', 'false');
  renderScale();
}};
document.getElementById('scale-5col').onclick = () => {{
  wideScale = true;
  document.getElementById('scale-3col').setAttribute('aria-pressed', 'false');
  document.getElementById('scale-5col').setAttribute('aria-pressed', 'true');
  renderScale();
}};

const hash = new URLSearchParams(location.hash.replace(/^#/, ''));
if (hash.get('tab') && tabs.includes(hash.get('tab'))) selectTab(hash.get('tab'));
if (hash.get('hue') === '1') {{ noHue = false; document.getElementById('toggle-hue').setAttribute('aria-pressed', 'false'); }}
if (hash.get('labels') === '0') {{ hideLabels = true; document.getElementById('toggle-labels').setAttribute('aria-pressed', 'true'); }}
if (hash.get('wide') === '1') {{ wideScale = true; document.getElementById('scale-3col').setAttribute('aria-pressed', 'false'); document.getElementById('scale-5col').setAttribute('aria-pressed', 'true'); }}

renderAll();
</script>
</body>
</html>
"""
    OUT_HTML.write_text(html, encoding="utf-8")
    print(f"Generated {OUT_HTML} ({len(html):,} bytes)")


if __name__ == "__main__":
    build_sheet()
