// Arena of Ideas — Hybrid Web Codex
// Grid and inspector share a live Forge worker and one WebGL surface.
// Inspect: WebGL2 exact port of assets/shaders/card_surface.wgsl + live WASM 2.5D POM
// portrait parallax from crates/arena_card_render.

const COLOR_ORDER = ["solar", "crimson", "cobalt", "emerald", "violet"];
const COLOR_HEX = {
  solar: "#d6a83d",
  crimson: "#d1332e",
  cobalt: "#388fe0",
  emerald: "#2ead61",
  violet: "#9e42d6",
};
const KIND_ORDER = ["card", "token"];
const KIND_LABEL = { card: "Cards", token: "Tokens" };

const state = {
  manifest: null,
  playable: false,
  color: "all",
  kind: "all",
  gridGolden: false,
  filtered: [],
  activeIndex: -1,
  inspectGolden: false,
};

const els = {
  count: document.getElementById("codex-count"),
  colorFilters: document.getElementById("color-filters"),
  kindFilters: document.getElementById("kind-filters"),
  gridGoldenBtn: document.getElementById("grid-golden-btn"),
  grid: document.getElementById("card-grid"),
  empty: document.getElementById("empty-state"),
  modal: document.getElementById("inspect-modal"),
  rear: document.getElementById("rear-card"),
  canvasWrap: document.getElementById("inspect-canvas-wrap"),
  canvas: document.getElementById("inspect-canvas"),
  shadow: document.getElementById("inspect-shadow"),
  pomStatus: document.getElementById("pom-status"),
  eyebrow: document.getElementById("inspect-eyebrow"),
  title: document.getElementById("inspect-title"),
  idea: document.getElementById("inspect-idea"),
  goldenBtn: document.getElementById("inspect-golden-btn"),
  copyLinkBtn: document.getElementById("inspect-copy-link"),
  footnote: document.getElementById("inspect-footnote"),
  closeBtn: document.getElementById("inspect-close"),
  prevBtn: document.getElementById("inspect-prev"),
  nextBtn: document.getElementById("inspect-next"),
};

// ---------------------------------------------------------------------------
// Off-thread WASM Forge Worker + Plate / Image Caches
// ---------------------------------------------------------------------------

let pomWorker = null;
const plateCache = new Map();
const imageCache = new Map();

function ensurePomWorker() {
  if (pomWorker) return pomWorker;
  pomWorker = new Worker(new URL("./pom-worker.js", import.meta.url), { type: "module" });
  return pomWorker;
}

async function fetchPlateBytes(platePath) {
  if (!platePath) return null;
  if (plateCache.has(platePath)) return plateCache.get(platePath);
  const pending = fetch(`./${platePath}`).then(async res => {
    if (!res.ok) throw new Error(`plate ${platePath}: ${res.status}`);
    return new Uint8Array(await res.arrayBuffer());
  });
  plateCache.set(platePath, pending);
  pending.catch(() => plateCache.delete(platePath));
  return pending;
}

function loadImage(relPath) {
  if (imageCache.has(relPath)) return imageCache.get(relPath);
  const p = new Promise((resolve, reject) => {
    const img = new Image();
    img.decoding = "async";
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error(`Failed to load ${relPath}`));
    img.src = `./${relPath}`;
  });
  imageCache.set(relPath, p);
  p.catch(() => imageCache.delete(relPath));
  return p;
}

// ---------------------------------------------------------------------------
// WebGL2 Card Surface Renderer (exact port of assets/shaders/card_surface.wgsl
// + GPU aperture composite for live 516x332 WASM 2.5D POM portrait)
// ---------------------------------------------------------------------------

const VERT_SRC = `#version 300 es
precision highp float;

layout(location = 0) in vec2 a_pos;
layout(location = 1) in vec2 a_uv;

uniform vec2 u_tilt;      // xy in [-1..1] (+x right, +y top)
uniform float u_max_angle;
uniform bool u_rear;
uniform bool u_grid;

out vec2 v_uv;

void main() {
  v_uv = a_uv;
  if (u_grid) {
    // The whole tile already rotates in CSS space, including its shadow.
    gl_Position = vec4(a_pos, 0., 1.);
    return;
  }
  if (u_rear) {
    gl_Position = vec4((a_pos * vec2(280.,348.25) + vec2(128.,0.)) / vec2(480.,470.),0.,1.);
    return;
  }
  // Same design pixels and perspective as the Bevy table.
  vec3 p = vec3(a_pos * vec2(320.,398.), 0.);
  float yaw = u_tilt.x * u_max_angle;
  float pitch = -u_tilt.y * u_max_angle;

  float cp = cos(pitch), sp = sin(pitch);
  vec3 p1 = vec3(p.x, p.y * cp - p.z * sp, p.y * sp + p.z * cp);

  float cy = cos(yaw), sy = sin(yaw);
  vec3 p2 = vec3(p1.x * cy + p1.z * sy, p1.y, -p1.x * sy + p1.z * cy);
  float depth = 1880. - p2.z;
  gl_Position = vec4((p2.xy + vec2(-88.,0.)) * 1880. / vec2(480.,470.), 0., depth);

}
`;

const FRAG_SRC = `#version 300 es
precision highp float;

in vec2 v_uv;
out vec4 out_color;

uniform sampler2D u_face_tex;
uniform sampler2D u_mask_tex;
uniform sampler2D u_portrait_tex;

uniform vec2 u_state;     // tilt
uniform vec2 u_fx;        // live portrait and Golden keyline

// Filter in linear light with the same four sample positions as Bevy.
vec4 printSample(vec2 uv) {
  vec4 face = texture(u_face_tex, uv);
  if (u_fx.x > 0.5) {
    vec4 ink = texture(u_mask_tex, uv);
    if (ink.a > 0.) {
      // Match the integer center crop in grid::composite.
      ivec2 src = ivec2(uv * vec2(640.,796.)) * 516 / 640 + ivec2(0,10);
      face.rgb = mix(ink.rgb, texelFetch(u_portrait_tex, src, 0).rgb, ink.a);
    }
  }
  return vec4(pow(face.rgb, vec3(2.2)),face.a);
}

void main() {
  vec2 dx = dFdx(v_uv) * .25;
  vec2 dy = dFdy(v_uv) * .25;
  vec4 base = .25 * (printSample(v_uv-dx-dy) + printSample(v_uv+dx-dy)
                   + printSample(v_uv-dx+dy) + printSample(v_uv+dx+dy));
  if (base.a < .01) discard;
  vec3 col = base.rgb;
  vec2 p = v_uv * vec2(640.,796.);
  vec2 q = abs(p - vec2(320.,398.)) - vec2(290.,368.);
  float edge = 30. - length(max(q, vec2(0.))) - min(max(q.x,q.y),0.);
  bool line = (edge > 1.5 && edge < 7.5) || (u_fx.y > 0.5 && edge > 14. && edge < 17.) ||
      (p.y > 484. && p.y < 490. && p.x > 10. && p.x < 630.);
  if (line) {
    float offset = v_uv.x + v_uv.y * 0.65 - 0.825 + dot(u_state.xy,vec2(0.53,-0.34));
    float shine = exp(-offset*offset*46.) * min(length(u_state.xy),1.) * 0.32;
    col += (vec3(1.)-col) * vec3(1.,0.91,0.68) * shine;
  }
  out_color = vec4(pow(col,vec3(1./2.2)),base.a);
}
`;

class InspectRenderer {
  constructor(canvas) {
    this.canvas = canvas;
    this.gl = canvas.getContext("webgl2", {
      alpha: true,
      antialias: true,
      premultipliedAlpha: false,
    });
    if (!this.gl) {
      throw new Error("WebGL2 not supported");
    }
    this.initGL();
    this.tilt = { x: 0, y: 0 };
    this.targetTilt = { x: 0, y: 0 };
    this.lastWasmTilt = { x: 99, y: 99 };
    this.workerBusy = false;
    this.pendingTilt = null;
    this.hasLivePortrait = false;
    this.golden = false;
    this.running = false;
    this.rafId = 0;
    this.lastFrameTime = 0;
    this.loadToken = 0;
    this.bindWorker();
  }

  bindWorker() {
    const worker = ensurePomWorker();
    worker.onmessage = (e) => {
      const msg = e.data;
      if (msg.type === "ready") return;
      if (msg.token !== this.loadToken) return;
      if (msg.type === "frame") {
        this.workerBusy = false;
        const rgba = new Uint8Array(msg.buffer);
        this.uploadPortraitRGBA(rgba, msg.width, msg.height);
        if (!this.hasLivePortrait) {
          this.hasLivePortrait = true;
          els.pomStatus.textContent = "Live relief";
          els.pomStatus.classList.add("is-live");
        }
        if (this.pendingTilt) {
          const next = this.pendingTilt;
          this.pendingTilt = null;
          this.dispatchTilt(next.x, next.y);
        }
      } else if (msg.type === "error") {
        this.workerBusy = false;
        console.warn("2.5D POM worker error:", msg.message);
        els.pomStatus.textContent = "Static print";
      }
    };
  }

  dispatchTilt(tx, ty) {
    if (!this.hasLivePortrait) return;
    if (this.workerBusy) {
      this.pendingTilt = { x: tx, y: ty };
      return;
    }
    this.workerBusy = true;
    this.lastWasmTilt.x = tx;
    this.lastWasmTilt.y = ty;
    ensurePomWorker().postMessage({
      type: "tilt",
      token: this.loadToken,
      tiltX: tx,
      tiltY: ty,
    });
  }

  initGL() {
    const gl = this.gl;
    const vs = this.compile(gl.VERTEX_SHADER, VERT_SRC);
    const fs = this.compile(gl.FRAGMENT_SHADER, FRAG_SRC);
    const prog = gl.createProgram();
    gl.attachShader(prog, vs);
    gl.attachShader(prog, fs);
    gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
      throw new Error(gl.getProgramInfoLog(prog) || "GL link error");
    }
    this.prog = prog;

    // Quad: pos (x,y) + uv (u,v) where v=0 is top
    const verts = new Float32Array([
      -1, 1, 0, 0,
      1, 1, 1, 0,
      -1, -1, 0, 1,
      1, -1, 1, 1,
    ]);
    this.vao = gl.createVertexArray();
    gl.bindVertexArray(this.vao);
    const vbo = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
    gl.bufferData(gl.ARRAY_BUFFER, verts, gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 16, 0);
    gl.enableVertexAttribArray(1);
    gl.vertexAttribPointer(1, 2, gl.FLOAT, false, 16, 8);

    this.uTilt = gl.getUniformLocation(prog, "u_tilt");
    this.uMaxAngle = gl.getUniformLocation(prog, "u_max_angle");
    this.uGrid = gl.getUniformLocation(prog, "u_grid");
    this.uRear = gl.getUniformLocation(prog, "u_rear");
    this.uState = gl.getUniformLocation(prog, "u_state");
    this.uFx = gl.getUniformLocation(prog, "u_fx");
    this.uFaceTex = gl.getUniformLocation(prog, "u_face_tex");
    this.uMaskTex = gl.getUniformLocation(prog, "u_mask_tex");
    this.uPortraitTex = gl.getUniformLocation(prog, "u_portrait_tex");

    this.faceTex = this.createTex(gl.LINEAR);
    this.rearTex = this.createTex(gl.LINEAR);
    this.maskTex = this.createTex(gl.NEAREST);
    this.portraitTex = this.createTex(gl.LINEAR);
    this.portraitAllocated = false;

    gl.disable(gl.BLEND);
  }

  compile(type, src) {
    const gl = this.gl;
    const sh = gl.createShader(type);
    gl.shaderSource(sh, src);
    gl.compileShader(sh);
    if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
      throw new Error(gl.getShaderInfoLog(sh) || "GL shader error");
    }
    return sh;
  }

  createTex(filter) {
    const gl = this.gl;
    const tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, filter);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, filter);
    gl.texImage2D(
      gl.TEXTURE_2D,
      0,
      gl.RGBA,
      1,
      1,
      0,
      gl.RGBA,
      gl.UNSIGNED_BYTE,
      new Uint8Array([0, 0, 0, 0]),
    );
    return tex;
  }

  uploadImage(tex, img) {
    const gl = this.gl;
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img);
  }

  uploadPortraitRGBA(rgba, w, h) {
    const gl = this.gl;
    gl.bindTexture(gl.TEXTURE_2D, this.portraitTex);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
    if (!this.portraitAllocated) {
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, rgba);
      this.portraitAllocated = true;
    } else {
      gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, rgba);
    }
  }

  resize() {
    if (this.gridFrame) {
      if (this.canvas.width !== 640) this.canvas.width = 640;
      if (this.canvas.height !== 796) this.canvas.height = 796;
      return;
    }
    const rect = this.canvas.getBoundingClientRect();
    const dpr = Math.min(3, Math.max(window.devicePixelRatio || 1, 960 / rect.width));
    const w = Math.max(1, Math.round(rect.width * dpr));
    const h = Math.max(1, Math.round(rect.height * dpr));
    if (this.canvas.width !== w || this.canvas.height !== h) {
      this.canvas.width = w;
      this.canvas.height = h;
    }
  }

  async setCard(entry, golden) {
    const token = ++this.loadToken;
    this.canvas.style.visibility = "hidden";
    els.rear.setAttribute("aria-label", golden ? "Bring Base forward" : "Bring Golden forward");
    this.golden = Boolean(golden && entry.golden);
    this.hasLivePortrait = false;
    this.workerBusy = false;
    this.pendingTilt = null;
    this.lastWasmTilt = { x: 99, y: 99 };

    els.pomStatus.textContent = "Loading 2.5D…";
    els.pomStatus.classList.remove("is-live");

    const facePath = this.golden && entry.golden ? entry.golden.face : entry.face;
    const [faceImg, rearImg, maskImg] = await Promise.all([
      loadImage(facePath),
      this.gridFrame ? null : loadImage(golden ? entry.face : entry.golden.face),
      loadImage(golden ? entry.golden.mask : entry.mask),
    ]);
    if (token !== this.loadToken) return;
    this.uploadImage(this.faceTex, faceImg);
    if (rearImg) this.uploadImage(this.rearTex, rearImg);
    this.uploadImage(this.maskTex, maskImg);
    if (!this.gridFrame) this.canvas.style.visibility = "visible";

    // Fetch plate and initialize off-thread WASM ForgeSession
    try {
      const plateBytes = await fetchPlateBytes(entry.plate);
      if (token !== this.loadToken) return;
      this.workerBusy = true;
      this.lastWasmTilt = { x: this.tilt.x, y: this.tilt.y };
      const plateBuf = plateBytes ? plateBytes.slice().buffer : null;
      ensurePomWorker().postMessage(
        {
          type: "load",
          token,
          plateBytes: plateBuf,
          chainJson: JSON.stringify(entry.chain),
          tiltX: this.tilt.x,
          tiltY: this.tilt.y,
        },
        plateBuf ? [plateBuf] : [],
      );
    } catch (err) {
      if (token !== this.loadToken) return;
      console.warn("2.5D POM fallback to static face:", err);
      els.pomStatus.textContent = "Static print";
    }
  }

  start() {
    if (this.running) return;
    this.running = true;
    this.lastFrameTime = performance.now();
    const tick = (now) => {
      if (!this.running) return;
      this.renderFrame(now);
      this.rafId = requestAnimationFrame(tick);
    };
    this.rafId = requestAnimationFrame(tick);
  }

  stop() {
    this.running = false;
    cancelAnimationFrame(this.rafId);
    this.loadToken++;
    this.workerBusy = false;
    this.pendingTilt = null;
  }

  renderFrame(now) {
    const dt = Math.min((now - this.lastFrameTime) / 1000, 0.05);
    this.lastFrameTime = now;

    if (this.gridFrame) {
      const t = gridTilts.get(this.gridFrame);
      if (!t) return;
      this.tilt.x = t.x;
      this.tilt.y = t.y;
    } else {
      this.smoothTilt(dt);
    }
    this.draw();
  }

  smoothTilt(dt) {
    const tiltSmooth = 1.0 - Math.exp(-20.0 * dt);
    this.tilt.x += (this.targetTilt.x - this.tilt.x) * tiltSmooth;
    this.tilt.y += (this.targetTilt.y - this.tilt.y) * tiltSmooth;
    if (
      Math.hypot(this.tilt.x, this.tilt.y) < 0.004 &&
      this.targetTilt.x === 0 &&
      this.targetTilt.y === 0
    ) {
      this.tilt.x = 0;
      this.tilt.y = 0;
    }

    // Shift floating shadow subtly opposite to tilt
    const sx = (-this.tilt.x * 16).toFixed(1);
    const sy = (20 + this.tilt.y * 12).toFixed(1);
    els.shadow.style.transform = `translate3d(${sx}px, ${sy}px, 0)`;
  }

  draw() {
    // Stream live 2.5D POM portrait updates off-thread whenever tilt moved
    if (this.hasLivePortrait) {
      const moved = Math.hypot(
        this.tilt.x - this.lastWasmTilt.x,
        this.tilt.y - this.lastWasmTilt.y,
      );
      if (moved > 0.006 || (moved && !this.tilt.x && !this.tilt.y)) {
        this.dispatchTilt(this.tilt.x, this.tilt.y);
      }
    }

    this.resize();
    const gl = this.gl;
    gl.viewport(0, 0, this.canvas.width, this.canvas.height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);

    gl.useProgram(this.prog);
    gl.bindVertexArray(this.vao);

    gl.activeTexture(gl.TEXTURE0);
    gl.uniform1i(this.uFaceTex, 0);

    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, this.maskTex);
    gl.uniform1i(this.uMaskTex, 1);

    gl.activeTexture(gl.TEXTURE2);
    gl.bindTexture(gl.TEXTURE_2D, this.portraitTex);
    gl.uniform1i(this.uPortraitTex, 2);

    gl.uniform2f(this.uTilt, this.tilt.x, this.tilt.y);
    gl.uniform1f(this.uMaxAngle, 0.24);

    gl.activeTexture(gl.TEXTURE0);
    gl.uniform1i(this.uGrid, Number(Boolean(this.gridFrame)));
    if (!this.gridFrame) {
      gl.bindTexture(gl.TEXTURE_2D, this.rearTex);
      gl.uniform1i(this.uRear, 1);
      gl.uniform2f(this.uState, 0, 0);
      gl.uniform2f(this.uFx, 0, 0);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    }
    gl.bindTexture(gl.TEXTURE_2D, this.faceTex);
    gl.uniform1i(this.uRear, 0);
    gl.uniform2f(this.uState, this.tilt.x, this.tilt.y);
    gl.uniform2f(this.uFx, Number(this.hasLivePortrait), Number(this.golden));
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    if (this.gridFrame && this.hasLivePortrait) this.canvas.style.visibility = "visible";
  }
}

let inspectRenderer = null;

// Move one surface between tiles. Each setCard/stop invalidates in-flight
// responses, so rapid pointer movement cannot paint a previous portrait.
function showGridRelief(frame, entry, golden) {
  if (inspectRenderer?.gridFrame === frame || !els.modal.hidden) return;
  inspectRenderer ??= new InspectRenderer(els.canvas);
  inspectRenderer.gridFrame = frame;
  frame.appendChild(els.canvas);
  inspectRenderer.setCard(entry, golden);
  inspectRenderer.start();
}

function releaseGridRelief() {
  if (!inspectRenderer?.gridFrame) return;
  inspectRenderer.stop();
  inspectRenderer.gridFrame = null;
  inspectRenderer.tilt = { x: 0, y: 0 };
  els.canvasWrap.appendChild(els.canvas);
}

// Request the relief alongside visible tiles so it is ready on first hover.
const visiblePrints = new IntersectionObserver(records => {
  for (const {target, isIntersecting} of records) {
    if (!isIntersecting) continue;
    visiblePrints.unobserve(target);
    fetchPlateBytes(target.dataset.plate).catch(console.warn);
    loadImage(target.dataset.mask).catch(console.warn);
  }
});

// ---------------------------------------------------------------------------
// Grid Hover Tilt (smooth damped 3D tilt + frame highlights, 60fps CSS vars)
// ---------------------------------------------------------------------------

const gridTilts = new Map();
let gridAnimRaf = 0;
let gridAnimLast = 0;

function ensureGridAnim() {
  if (gridAnimRaf) return;
  gridAnimLast = performance.now();
  const step = (now) => {
    const dt = Math.min((now - gridAnimLast) / 1000, 0.05);
    gridAnimLast = now;
    const smooth = 1.0 - Math.exp(-20.0 * dt);
    let anyActive = false;

    for (const [frame, t] of gridTilts.entries()) {
      t.x += (t.tx - t.x) * smooth;
      t.y += (t.ty - t.y) * smooth;
      t.e += (t.te - t.e) * (1.0 - Math.exp(-12.0 * dt));

      const still =
        Math.abs(t.tx - t.x) < 0.002 &&
        Math.abs(t.ty - t.y) < 0.002 &&
        Math.abs(t.te - t.e) < 0.005;

      if (still) {
        t.x = t.tx;
        t.y = t.ty;
        t.e = t.te;
        if (t.tx === 0 && t.ty === 0 && t.te === 0) {
          gridTilts.delete(frame);
          if (inspectRenderer?.gridFrame === frame) releaseGridRelief();
        }
      } else {
        anyActive = true;
      }

      const ry = (t.x * 12.0).toFixed(2);
      const rx = (-t.y * 12.0).toFixed(2);
      const sc = (1 + t.e * 0.035).toFixed(4);
      const sx = (-t.x * 10).toFixed(1);
      const sy = (14 + t.e * 10 + t.y * 8).toFixed(1);
      const sb = (26 + t.e * 16).toFixed(1);

      frame.style.setProperty("--ry", `${ry}deg`);
      frame.style.setProperty("--rx", `${rx}deg`);
      frame.style.setProperty("--sc", sc);
      frame.style.setProperty("--sx", `${sx}px`);
      frame.style.setProperty("--sy", `${sy}px`);
      frame.style.setProperty("--sb", `${sb}px`);
      frame.style.setProperty("--shine", Math.min(Math.hypot(t.x,t.y),1)*0.45);
      frame.style.setProperty("--phase", `${50 - t.x*32 + t.y*21}%`);
    }

    if (anyActive) {
      gridAnimRaf = requestAnimationFrame(step);
    } else {
      gridAnimRaf = 0;
    }
  };
  gridAnimRaf = requestAnimationFrame(step);
}

function attachGridTilt(tile, frame, entry, golden) {
  frame.dataset.plate = entry.plate;
  frame.dataset.mask = golden ? entry.golden.mask : entry.mask;
  visiblePrints.observe(frame);
  let press = null;
  let dragged = false;
  tile.addEventListener("pointerdown", e => {
    press = [e.clientX, e.clientY];
    dragged = false;
  });
  tile.addEventListener("click", e => {
    if (dragged && e.detail) e.stopImmediatePropagation();
  });
  function move(e) {
    if (press && Math.hypot(e.clientX - press[0], e.clientY - press[1]) > 8) dragged = true;
    if (!e.isPrimary || !els.modal.hidden) return;
    const rect = frame.getBoundingClientRect();
    const tx = Math.max(-1, Math.min(1, ((e.clientX - rect.left) / rect.width) * 2 - 1));
    const ty = Math.max(-1, Math.min(1, 1 - ((e.clientY - rect.top) / rect.height) * 2));
    const t = gridTilts.get(frame) || { x: 0, y: 0, e: 0 };
    gridTilts.set(frame, Object.assign(t, { tx, ty, te: 1 }));
    ensureGridAnim();
    showGridRelief(frame, entry, golden);
  }
  function leave() {
    press = null;
    const t = gridTilts.get(frame);
    if (!t) return;
    Object.assign(t, { tx: 0, ty: 0, te: 0 });
    ensureGridAnim();
  }
  tile.addEventListener("pointerenter", move);
  tile.addEventListener("pointermove", move);
  tile.addEventListener("pointerleave", leave);
  tile.addEventListener("pointercancel", leave);
  tile.addEventListener("pointerup", e => {
    press = null;
    if (e.pointerType === "touch") leave();
  });
}

// ---------------------------------------------------------------------------
// Filters & Grid Rendering
// ---------------------------------------------------------------------------

function buildFilters() {
  const cards = state.manifest.cards.filter(c => c.playable === state.playable);

  // Color filters — only colors present in forged set
  const colorCounts = new Map();
  for (const c of cards) {
    colorCounts.set(c.color, (colorCounts.get(c.color) || 0) + 1);
  }
  const colors = COLOR_ORDER.filter((id) => colorCounts.has(id));
  els.colorFilters.innerHTML = "";
  els.colorFilters.appendChild(makeFilterPill("All Colors", cards.length, state.color === "all", null, () => {
    state.color = "all";
    renderAll();
  }));
  for (const c of colors) {
    const label = c[0].toUpperCase() + c.slice(1);
    els.colorFilters.appendChild(
      makeFilterPill(label, colorCounts.get(c), state.color === c, COLOR_HEX[c], () => {
        state.color = c;
        renderAll();
      }),
    );
  }

  // Kind filters — only kinds present
  const kindCounts = new Map();
  for (const c of cards) {
    kindCounts.set(c.kind, (kindCounts.get(c.kind) || 0) + 1);
  }
  const kinds = KIND_ORDER.filter((k) => kindCounts.has(k));
  els.kindFilters.innerHTML = "";
  for (const playable of [false,true]) {
    const count = state.manifest.cards.filter(c => c.playable === playable).length;
    els.kindFilters.appendChild(makeFilterPill(playable ? "In play" : "Collection", count, playable === state.playable, null, () => {
      Object.assign(state,{playable, kind:"all", color:"all"});
      renderAll();
    }));
  }
  if (kinds.length > 1) {
    els.kindFilters.appendChild(makeFilterPill("All Types", cards.length, state.kind === "all", null, () => {
      state.kind = "all";
      renderAll();
    }));
    for (const k of kinds) {
      els.kindFilters.appendChild(
        makeFilterPill(KIND_LABEL[k], kindCounts.get(k), state.kind === k, null, () => {
          state.kind = k;
          renderAll();
        }),
      );
    }
  }
}

function makeFilterPill(label, count, active, gemColor, onClick) {
  const btn = document.createElement("button");
  btn.type = "button";
  btn.className = `pill${active ? " is-active" : ""}`;
  if (gemColor) {
    const gem = document.createElement("span");
    gem.className = "gem";
    gem.style.background = gemColor;
    btn.appendChild(gem);
  }
  btn.appendChild(document.createTextNode(label));
  const cnt = document.createElement("span");
  cnt.className = "count";
  cnt.textContent = String(count);
  btn.appendChild(cnt);
  btn.addEventListener("click", onClick);
  return btn;
}

function computeFiltered() {
  return state.manifest.cards.filter((c) => {
    if (c.playable !== state.playable) return false;
    if (state.color !== "all" && c.color !== state.color) {
      return false;
    }
    if (state.kind !== "all" && c.kind !== state.kind) {
      return false;
    }
    return true;
  });
}

function renderGrid() {
  releaseGridRelief();
  visiblePrints.disconnect();
  gridTilts.clear();
  state.filtered = computeFiltered();
  els.count.textContent = `${state.filtered.length} prints · ${state.playable ? "In play" : "Collection"}`;
  els.grid.innerHTML = "";
  els.empty.hidden = state.filtered.length > 0;

  state.filtered.forEach((entry, idx) => {
    const useGolden = state.gridGolden && Boolean(entry.golden);
    const tile = document.createElement("button");
    tile.type = "button";
    tile.className = "card-tile";
    tile.setAttribute("aria-label", `Inspect ${entry.name}`);

    const frame = document.createElement("div");
    frame.className = `card-frame${useGolden ? " is-golden" : ""}`;

    const img = document.createElement("img");
    img.src = `./${useGolden ? entry.golden.face : entry.face}`;
    img.alt = entry.name;
    img.loading = idx < 8 ? "eager" : "lazy";
    img.width = 640;
    img.height = 796;
    frame.appendChild(img);

    const caption = document.createElement("div");
    caption.className = "card-caption";
    const nameSpan = document.createElement("span");
    nameSpan.textContent = useGolden ? `★ ${entry.name}` : entry.name;
    const metaSpan = document.createElement("span");
    metaSpan.className = "card-caption-meta";
    metaSpan.textContent = entry.kind === "token" ? "token" : `tier ${entry.tier_roman}`;
    caption.append(nameSpan, metaSpan);

    tile.append(frame, caption);
    attachGridTilt(tile, frame, entry, useGolden);
    tile.addEventListener("click", () => openInspect(idx));
    els.grid.appendChild(tile);
  });
}

function renderAll() {
  buildFilters();
  renderGrid();
}

// ---------------------------------------------------------------------------
// Inspect Modal
// ---------------------------------------------------------------------------

function updateInspectInfo(entry) {
  const golden = state.inspectGolden && Boolean(entry.golden);
  const kindLabel = entry.kind === "token" ? "summoned token" : `tier ${entry.tier_roman}`;
  els.eyebrow.textContent = `${entry.color} · ${kindLabel}`;
  els.eyebrow.style.color = COLOR_HEX[entry.color] || "var(--brass)";
  els.title.textContent = golden ? `★ ${entry.name}` : entry.name;

  els.idea.textContent = golden ? entry.golden.copy : entry.base_copy;

  if (entry.golden) {
    els.goldenBtn.hidden = false;
    els.goldenBtn.classList.toggle("is-active", golden);
    els.goldenBtn.setAttribute("aria-pressed", String(golden));
  } else {
    els.goldenBtn.hidden = true;
  }

  const parts = [];
  if (entry.author) parts.push(entry.author);
  parts.push(`${state.activeIndex + 1} / ${state.filtered.length}`);
  els.footnote.textContent = parts.join(" · ");
}

function openInspect(idx, updateHash = true) {
  if (idx < 0 || idx >= state.filtered.length) return;
  releaseGridRelief();
  state.activeIndex = idx;
  const entry = state.filtered[idx];
  state.inspectGolden = state.gridGolden && Boolean(entry.golden);

  els.modal.hidden = false;
  document.body.classList.add("modal-open");
  updateInspectInfo(entry);

  if (!inspectRenderer) {
    inspectRenderer = new InspectRenderer(els.canvas);
  }
  inspectRenderer.targetTilt = { x: 0, y: 0 };
  inspectRenderer.start();
  inspectRenderer.setCard(entry, state.inspectGolden);

  if (updateHash) {
    history.replaceState(null, "", `#${entry.id}`);
  }
}

function closeInspect() {
  if (els.modal.hidden) return;
  els.modal.hidden = true;
  document.body.classList.remove("modal-open");
  state.activeIndex = -1;
  if (inspectRenderer) {
    inspectRenderer.stop();
  }
  if (location.hash) {
    history.replaceState(null, "", location.pathname + location.search);
  }
}

function stepInspect(delta) {
  if (state.activeIndex < 0 || state.filtered.length === 0) return;
  const next = (state.activeIndex + delta + state.filtered.length) % state.filtered.length;
  openInspect(next);
}

// Pointer tilt on inspected card (mouse hover + touch drag)
function updateInspectTiltFromEvent(e) {
  if (!inspectRenderer) return;
  const rect = els.canvasWrap.getBoundingClientRect();
  const cx = rect.left + rect.width * (392 / 960);
  const cy = rect.top + rect.height * 0.5;
  const halfW = rect.width / 3;
  const halfH = rect.height * (398 / 940);
  const relX = (e.clientX - cx) / halfW;
  const relY = (cy - e.clientY) / halfH;
  if (Math.abs(relX) <= 1.35 && Math.abs(relY) <= 1.35) {
    inspectRenderer.targetTilt.x = Math.max(-1, Math.min(1, relX));
    inspectRenderer.targetTilt.y = Math.max(-1, Math.min(1, relY));
  } else {
    inspectRenderer.targetTilt.x = 0;
    inspectRenderer.targetTilt.y = 0;
  }
}

els.canvasWrap.addEventListener("pointermove", updateInspectTiltFromEvent);
els.canvasWrap.addEventListener("pointerdown", (e) => {
  if (e.pointerType === "touch" && e.target !== els.rear) {
    els.canvasWrap.setPointerCapture(e.pointerId);
  }
  updateInspectTiltFromEvent(e);
});
els.canvasWrap.addEventListener("pointerleave", () => {
  if (!inspectRenderer) return;
  inspectRenderer.targetTilt.x = 0;
  inspectRenderer.targetTilt.y = 0;
});
els.canvasWrap.addEventListener("pointerup", (e) => {
  if (!inspectRenderer || e.pointerType !== "touch") return;
  inspectRenderer.targetTilt.x = 0;
  inspectRenderer.targetTilt.y = 0;
});

els.closeBtn.addEventListener("click", closeInspect);
els.prevBtn.addEventListener("click", () => stepInspect(-1));
els.nextBtn.addEventListener("click", () => stepInspect(1));
els.modal.addEventListener("click", (e) => {
  if (e.target === els.modal) closeInspect();
});

els.rear.addEventListener("click", () => els.goldenBtn.click());
els.goldenBtn.addEventListener("click", () => {
  const entry = state.filtered[state.activeIndex];
  if (!entry || !entry.golden) return;
  state.inspectGolden = !state.inspectGolden;
  updateInspectInfo(entry);
  if (inspectRenderer) {
    inspectRenderer.setCard(entry, state.inspectGolden);
  }
});

els.copyLinkBtn.addEventListener("click", async () => {
  try {
    await navigator.clipboard.writeText(location.href);
    const prev = els.copyLinkBtn.textContent;
    els.copyLinkBtn.textContent = "Copied!";
    setTimeout(() => {
      els.copyLinkBtn.textContent = prev;
    }, 1200);
  } catch {
    els.copyLinkBtn.textContent = location.hash || "Copied";
  }
});

els.gridGoldenBtn.addEventListener("click", () => {
  state.gridGolden = !state.gridGolden;
  els.gridGoldenBtn.classList.toggle("is-active", state.gridGolden);
  els.gridGoldenBtn.setAttribute("aria-pressed", String(state.gridGolden));
  renderGrid();
});

window.addEventListener("keydown", (e) => {
  if (els.modal.hidden) return;
  if (e.key === "Escape") closeInspect();
  else if (e.key.toLowerCase() === "g") els.goldenBtn.click();
  else if (e.key === "ArrowLeft") stepInspect(-1);
  else if (e.key === "ArrowRight") stepInspect(1);
});

// ---------------------------------------------------------------------------
// Boot
// ---------------------------------------------------------------------------

async function boot() {
  const res = await fetch("./codex.json");
  if (!res.ok) throw new Error(`codex.json: HTTP ${res.status}`);
  state.manifest = await res.json();

  // Preserve the same page order and previous/next sequence as the game.
  // Old links for starter-only cards predate the separate In play section.
  const slug = decodeURIComponent(location.hash.slice(1));
  const entry = state.manifest.cards.find(c => c.id === slug) ||
                state.manifest.cards.find(c => c.id === `game-${slug}`);
  state.playable = entry?.playable ?? false;
  renderAll();

  // Warm up off-thread WASM worker quietly after initial grid paint
  const warm = () => ensurePomWorker().postMessage({ type: "warmup" });
  if ("requestIdleCallback" in window) {
    requestIdleCallback(warm, { timeout: 1500 });
  } else {
    setTimeout(warm, 600);
  }

  if (entry) openInspect(state.filtered.indexOf(entry), false);
}

boot().catch((err) => {
  console.error(err);
  els.count.textContent = "Failed to load codex";
});
