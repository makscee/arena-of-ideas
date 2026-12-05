// Arena of Ideas — Hybrid Web Codex
// Grid: pre-baked lossless card faces with damped 3D hover tilt + satin foil sheen.
// Inspect: WebGL2 exact port of assets/shaders/card_surface.wgsl + live WASM 2.5D POM
// portrait parallax & lamp-orb sweep from crates/arena_card_render.

const COLOR_ORDER = ["gold", "crimson", "cobalt", "emerald", "violet"];
const COLOR_HEX = {
  gold: "#d6a83d",
  crimson: "#d1332e",
  cobalt: "#388fe0",
  emerald: "#2ead61",
  violet: "#9e42d6",
};
const KIND_ORDER = ["unit", "fusion", "token", "aura"];
const KIND_LABEL = {
  unit: "Units",
  fusion: "Fusions",
  token: "Tokens",
  aura: "Auras",
};

const state = {
  manifest: null,
  color: "all",
  kind: "all",
  gridAwoken: false,
  filtered: [],
  activeIndex: -1,
  inspectAwoken: false,
};

const els = {
  count: document.getElementById("codex-count"),
  colorFilters: document.getElementById("color-filters"),
  kindFilters: document.getElementById("kind-filters"),
  gridAwokenBtn: document.getElementById("grid-awoken-btn"),
  grid: document.getElementById("card-grid"),
  empty: document.getElementById("empty-state"),
  modal: document.getElementById("inspect-modal"),
  canvasWrap: document.getElementById("inspect-canvas-wrap"),
  canvas: document.getElementById("inspect-canvas"),
  shadow: document.getElementById("inspect-shadow"),
  pomStatus: document.getElementById("pom-status"),
  eyebrow: document.getElementById("inspect-eyebrow"),
  title: document.getElementById("inspect-title"),
  lineage: document.getElementById("inspect-lineage"),
  stats: document.getElementById("inspect-stats"),
  statPwr: document.getElementById("stat-pwr"),
  statHp: document.getElementById("stat-hp"),
  statTierWrap: document.getElementById("stat-tier-wrap"),
  statTier: document.getElementById("stat-tier"),
  idea: document.getElementById("inspect-idea"),
  awokenBtn: document.getElementById("inspect-awoken-btn"),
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
  const res = await fetch(`./${platePath}`);
  if (!res.ok) throw new Error(`plate ${platePath}: HTTP ${res.status}`);
  const bytes = new Uint8Array(await res.arrayBuffer());
  plateCache.set(platePath, bytes);
  return bytes;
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
uniform float u_idle_z;
uniform float u_aspect;   // canvas width / height

out vec2 v_uv;

void main() {
  v_uv = a_uv;
  // Card quad in world units (aspect 640 / 896)
  float card_h = 1.62;
  float card_w = card_h * (640.0 / 896.0);
  vec3 p = vec3(a_pos.x * card_w * 0.5, a_pos.y * card_h * 0.5, 0.0);

  // Exact EulerRot::YXZ(tilt.x * max_angle, -tilt.y * max_angle, 0.0) from src/board.rs
  float yaw = u_tilt.x * u_max_angle;
  float pitch = -u_tilt.y * u_max_angle;

  float cp = cos(pitch), sp = sin(pitch);
  vec3 p1 = vec3(p.x, p.y * cp - p.z * sp, p.y * sp + p.z * cp);

  float cy = cos(yaw), sy = sin(yaw);
  vec3 p2 = vec3(p1.x * cy + p1.z * sy, p1.y, -p1.x * sy + p1.z * cy);
  p2.z += u_idle_z;

  // Perspective camera at z = 3.25 looking at origin (FOV ~38 deg).
  // Put depth in clip-space w (do NOT pre-divide by depth) so WebGL performs
  // true perspective-correct UV interpolation with zero diagonal quad bending.
  float cam_z = 3.25;
  float f = 1.0 / tan(radians(19.0));
  float depth = cam_z - p2.z;

  float clip_x = p2.x * f / u_aspect;
  float clip_y = p2.y * f;
  float clip_z = (depth - 0.5) * 0.1;

  gl_Position = vec4(clip_x, clip_y, clip_z, depth);
}
`;

const FRAG_SRC = `#version 300 es
precision highp float;

in vec2 v_uv;
out vec4 out_color;

uniform sampler2D u_face_tex;
uniform sampler2D u_mask_tex;
uniform sampler2D u_portrait_tex;

uniform vec4 u_state;     // xy = tilt (-1..1), z = hover energy (0..1), w = is_dual
uniform vec4 u_fx;        // x = has_live_portrait, y = awoken gilt, z = is_aura, w = unused

void main() {
  vec4 base = texture(u_face_tex, v_uv);
  if (base.a < 0.01) {
    discard;
  }

  vec3 col = base.rgb;

  // Composite live 516x332 WASM 2.5D POM portrait inside the exact SDF aperture mask
  if (u_fx.x > 0.5) {
    float mask = texture(u_mask_tex, v_uv).r;
    if (mask > 0.5) {
      float px = v_uv.x * 640.0;
      float py = v_uv.y * 896.0;
      vec2 p_uv;
      if (u_fx.z > 0.5) {
        // Aura aperture: (80, 158, 480, 348) cover-cropped from 516x332
        float scale_x = (480.0 / 348.0) / (516.0 / 332.0);
        p_uv.x = 0.5 + (((px - 80.0) / 480.0) - 0.5) * scale_x;
        p_uv.y = (py - 158.0) / 348.0;
      } else {
        // Unit / Fusion aperture: (62, 136, 516, 332)
        p_uv.x = (px - 62.0) / 516.0;
        p_uv.y = (py - 136.0) / 332.0;
      }
      if (p_uv.x >= 0.0 && p_uv.x <= 1.0 && p_uv.y >= 0.0 && p_uv.y <= 1.0) {
        col = texture(u_portrait_tex, p_uv).rgb;
      }
    }
  }

  // Exact card_surface.wgsl shading & diagonal satin foil glint
  vec2 tilt = u_state.xy;
  float energy = u_state.z;
  float is_dual = u_state.w;
  float awoken = u_fx.y;

  // Convert sRGB to linear approximation for faithful blending
  vec3 lin = pow(max(col, vec3(0.0)), vec3(2.2));

  vec3 light_dir = normalize(vec3(-0.28 + tilt.x * 0.55, 0.35 - tilt.y * 0.55, 1.0));
  vec3 normal = normalize(vec3(tilt.x * 0.35, -tilt.y * 0.35, 1.0));
  float diffuse = 0.88 + 0.16 * clamp(dot(normal, light_dir), 0.0, 1.0);
  lin *= diffuse;

  float edge_d = min(min(v_uv.x, 1.0 - v_uv.x), min(v_uv.y, 1.0 - v_uv.y));

  if (awoken > 0.01) {
    float rim = smoothstep(0.055, 0.012, edge_d);
    float top_crest = smoothstep(0.14, 0.02, v_uv.y) * smoothstep(0.45, 0.0, abs(v_uv.x - 0.5));
    vec3 gold_col = vec3(0.98, 0.78, 0.30);
    lin = mix(lin, gold_col, rim * 0.62 * awoken);
    lin += vec3(0.98, 0.82, 0.36) * top_crest * 0.14 * awoken;
  }

  float sweep_pos = (v_uv.x * 0.72 + v_uv.y * 0.42) - (tilt.x * 0.48 - tilt.y * 0.32);
  float band = exp(-pow((sweep_pos - 0.56) * 5.2, 2.0));
  float glint_strength = (0.045 + 0.075 * energy) * (1.0 + 0.45 * is_dual + 0.55 * awoken);
  vec3 tint = mix(vec3(1.0, 0.96, 0.86), vec3(1.0, 0.90, 0.58), max(is_dual, awoken));
  lin += tint * band * glint_strength;

  vec3 srgb = pow(max(lin, vec3(0.0)), vec3(1.0 / 2.2));
  out_color = vec4(srgb, base.a);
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
    this.energy = 0.75;
    this.targetEnergy = 0.75;
    this.lastWasmTilt = { x: 99, y: 99 };
    this.workerBusy = false;
    this.pendingTilt = null;
    this.hasLivePortrait = false;
    this.isDual = false;
    this.isAura = false;
    this.awoken = false;
    this.running = false;
    this.rafId = 0;
    this.lastFrameTime = 0;
    this.startTime = performance.now();
    this.loadToken = 0;
    this.bindWorker();
  }

  bindWorker() {
    const worker = ensurePomWorker();
    worker.onmessage = (e) => {
      const msg = e.data;
      if (msg.type === "ready") return;
      if (msg.token !== this.loadToken) {
        if (msg.type === "frame" || msg.type === "error") {
          this.workerBusy = false;
        }
        return;
      }
      if (msg.type === "frame") {
        this.workerBusy = false;
        const rgba = new Uint8Array(msg.buffer);
        this.uploadPortraitRGBA(rgba, msg.width, msg.height);
        if (!this.hasLivePortrait) {
          this.hasLivePortrait = true;
          els.pomStatus.textContent = "2.5D POM Live";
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
        els.pomStatus.textContent = "3D Foil";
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
    this.uIdleZ = gl.getUniformLocation(prog, "u_idle_z");
    this.uAspect = gl.getUniformLocation(prog, "u_aspect");
    this.uState = gl.getUniformLocation(prog, "u_state");
    this.uFx = gl.getUniformLocation(prog, "u_fx");
    this.uFaceTex = gl.getUniformLocation(prog, "u_face_tex");
    this.uMaskTex = gl.getUniformLocation(prog, "u_mask_tex");
    this.uPortraitTex = gl.getUniformLocation(prog, "u_portrait_tex");

    this.faceTex = this.createTex(gl.LINEAR);
    this.maskTex = this.createTex(gl.NEAREST);
    this.portraitTex = this.createTex(gl.LINEAR);
    this.portraitAllocated = false;

    gl.enable(gl.BLEND);
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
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
    const rect = this.canvas.getBoundingClientRect();
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const w = Math.max(1, Math.round(rect.width * dpr));
    const h = Math.max(1, Math.round(rect.height * dpr));
    if (this.canvas.width !== w || this.canvas.height !== h) {
      this.canvas.width = w;
      this.canvas.height = h;
    }
  }

  async setCard(entry, awoken) {
    const token = ++this.loadToken;
    this.isDual = Boolean(entry.secondary);
    this.isAura = entry.kind === "aura";
    this.awoken = Boolean(awoken && entry.awoken);
    this.hasLivePortrait = false;
    this.workerBusy = false;
    this.pendingTilt = null;
    this.lastWasmTilt = { x: 99, y: 99 };

    els.pomStatus.textContent = "Loading 2.5D…";
    els.pomStatus.classList.remove("is-live");

    const facePath = this.awoken && entry.awoken ? entry.awoken.face : entry.face;
    const [faceImg, maskImg] = await Promise.all([
      loadImage(facePath),
      loadImage(entry.mask),
    ]);
    if (token !== this.loadToken) return;
    this.uploadImage(this.faceTex, faceImg);
    this.uploadImage(this.maskTex, maskImg);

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
      els.pomStatus.textContent = "3D Foil";
    }
  }

  async setAwoken(entry, awoken) {
    this.awoken = Boolean(awoken && entry.awoken);
    const facePath = this.awoken && entry.awoken ? entry.awoken.face : entry.face;
    const faceImg = await loadImage(facePath);
    this.uploadImage(this.faceTex, faceImg);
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
    const elapsed = (now - this.startTime) / 1000;

    // Exact damping constants from src/board.rs (20.0 for tilt, 12.0 for energy)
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

    const energySmooth = 1.0 - Math.exp(-12.0 * dt);
    this.energy += (this.targetEnergy - this.energy) * energySmooth;

    // Stream live 2.5D POM portrait updates off-thread whenever tilt moved
    if (this.hasLivePortrait) {
      const moved = Math.hypot(
        this.tilt.x - this.lastWasmTilt.x,
        this.tilt.y - this.lastWasmTilt.y,
      );
      if (moved > 0.006) {
        this.dispatchTilt(this.tilt.x, this.tilt.y);
      }
    }

    // Shift floating shadow subtly opposite to tilt
    const sx = (-this.tilt.x * 16).toFixed(1);
    const sy = (20 + this.tilt.y * 12).toFixed(1);
    els.shadow.style.transform = `translate3d(${sx}px, ${sy}px, 0)`;

    this.resize();
    const gl = this.gl;
    gl.viewport(0, 0, this.canvas.width, this.canvas.height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);

    gl.useProgram(this.prog);
    gl.bindVertexArray(this.vao);

    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.faceTex);
    gl.uniform1i(this.uFaceTex, 0);

    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, this.maskTex);
    gl.uniform1i(this.uMaskTex, 1);

    gl.activeTexture(gl.TEXTURE2);
    gl.bindTexture(gl.TEXTURE_2D, this.portraitTex);
    gl.uniform1i(this.uPortraitTex, 2);

    const idleZ = Math.sin(elapsed * 1.4) * 0.03;
    gl.uniform2f(this.uTilt, this.tilt.x, this.tilt.y);
    gl.uniform1f(this.uMaxAngle, 0.24);
    gl.uniform1f(this.uIdleZ, idleZ);
    gl.uniform1f(this.uAspect, this.canvas.width / Math.max(1, this.canvas.height));
    gl.uniform4f(
      this.uState,
      this.tilt.x,
      this.tilt.y,
      this.energy,
      this.isDual ? 1.0 : 0.0,
    );
    gl.uniform4f(
      this.uFx,
      this.hasLivePortrait ? 1.0 : 0.0,
      this.awoken ? 1.0 : 0.0,
      this.isAura ? 1.0 : 0.0,
      0.0,
    );

    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
  }
}

let inspectRenderer = null;

// ---------------------------------------------------------------------------
// Grid Hover Tilt (smooth damped 3D tilt + satin foil sheen, 60fps CSS vars)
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
        }
      } else {
        anyActive = true;
      }

      // Match board.rs ±0.21 rad (~12deg) hover tilt
      const ry = (t.x * 12.0).toFixed(2);
      const rx = (t.y * 12.0).toFixed(2);
      const sc = (1 + t.e * 0.035).toFixed(4);
      const sx = (-t.x * 10).toFixed(1);
      const sy = (14 + t.e * 10 + t.y * 8).toFixed(1);
      const sb = (26 + t.e * 16).toFixed(1);
      const lit = (0.98 + t.e * 0.05 + (t.y * 0.04 - t.x * 0.03)).toFixed(3);
      const gx = (t.x * 26).toFixed(1);
      const gy = (-t.y * 18).toFixed(1);
      const glint = (0.04 + t.e * 0.14).toFixed(3);

      frame.style.setProperty("--ry", `${ry}deg`);
      frame.style.setProperty("--rx", `${rx}deg`);
      frame.style.setProperty("--sc", sc);
      frame.style.setProperty("--sx", `${sx}px`);
      frame.style.setProperty("--sy", `${sy}px`);
      frame.style.setProperty("--sb", `${sb}px`);
      frame.style.setProperty("--lit", lit);
      frame.style.setProperty("--gx", `${gx}%`);
      frame.style.setProperty("--gy", `${gy}%`);
      frame.style.setProperty("--glint", glint);
    }

    if (anyActive || gridTilts.size > 0) {
      gridAnimRaf = requestAnimationFrame(step);
    } else {
      gridAnimRaf = 0;
    }
  };
  gridAnimRaf = requestAnimationFrame(step);
}

function attachGridTilt(tile, frame) {
  tile.addEventListener("pointermove", (e) => {
    if (e.pointerType === "touch") return;
    const rect = frame.getBoundingClientRect();
    const rx = Math.max(-1, Math.min(1, ((e.clientX - rect.left) / rect.width) * 2 - 1));
    const ry = Math.max(-1, Math.min(1, 1 - ((e.clientY - rect.top) / rect.height) * 2));
    let t = gridTilts.get(frame);
    if (!t) {
      t = { x: 0, y: 0, e: 0, tx: rx, ty: ry, te: 1 };
      gridTilts.set(frame, t);
    } else {
      t.tx = rx;
      t.ty = ry;
      t.te = 1;
    }
    ensureGridAnim();
  });

  tile.addEventListener("pointerleave", () => {
    const t = gridTilts.get(frame);
    if (t) {
      t.tx = 0;
      t.ty = 0;
      t.te = 0;
      ensureGridAnim();
    }
  });
}

// ---------------------------------------------------------------------------
// Filters & Grid Rendering
// ---------------------------------------------------------------------------

function buildFilters() {
  const cards = state.manifest.cards;

  // Color filters — only colors present in forged set
  const colorCounts = new Map();
  for (const c of cards) {
    colorCounts.set(c.color, (colorCounts.get(c.color) || 0) + 1);
    if (c.secondary) {
      colorCounts.set(c.secondary, (colorCounts.get(c.secondary) || 0) + 1);
    }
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
    if (state.color !== "all" && c.color !== state.color && c.secondary !== state.color) {
      return false;
    }
    if (state.kind !== "all" && c.kind !== state.kind) {
      return false;
    }
    return true;
  });
}

function renderGrid() {
  state.filtered = computeFiltered();
  els.grid.innerHTML = "";
  els.empty.hidden = state.filtered.length > 0;

  state.filtered.forEach((entry, idx) => {
    const useAwoken = state.gridAwoken && Boolean(entry.awoken);
    const tile = document.createElement("button");
    tile.type = "button";
    tile.className = "card-tile";
    tile.setAttribute("aria-label", `Inspect ${entry.name}`);

    const frame = document.createElement("div");
    frame.className = `card-frame${useAwoken ? " is-awoken" : ""}`;

    const img = document.createElement("img");
    img.src = `./${useAwoken ? entry.awoken.face : entry.face}`;
    img.alt = entry.name;
    img.loading = idx < 8 ? "eager" : "lazy";
    img.width = 640;
    img.height = 896;
    frame.appendChild(img);

    const caption = document.createElement("div");
    caption.className = "card-caption";
    const nameSpan = document.createElement("span");
    nameSpan.textContent = useAwoken ? `★ ${entry.name}` : entry.name;
    const metaSpan = document.createElement("span");
    metaSpan.className = "card-caption-meta";
    metaSpan.textContent =
      entry.kind === "aura"
        ? `${entry.aura_kind} aura`
        : entry.kind === "token"
          ? "token"
          : `tier ${entry.tier_roman}`;
    caption.append(nameSpan, metaSpan);

    tile.append(frame, caption);
    attachGridTilt(tile, frame);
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
  const awoken = state.inspectAwoken && Boolean(entry.awoken);
  const colorLabel = entry.secondary
    ? `${entry.color} × ${entry.secondary}`
    : entry.color;
  const kindLabel =
    entry.kind === "aura"
      ? `${entry.aura_kind} aura`
      : entry.kind === "token"
        ? "summoned token"
        : entry.kind === "fusion"
          ? `fusion · tier ${entry.tier_roman}`
          : `tier ${entry.tier_roman} unit`;

  els.eyebrow.textContent = `${colorLabel} · ${kindLabel}`;
  els.eyebrow.style.color = COLOR_HEX[entry.color] || "var(--brass)";
  els.title.textContent = awoken ? `★ ${entry.name}` : entry.name;

  if (entry.lineage) {
    els.lineage.textContent = entry.lineage;
    els.lineage.hidden = false;
  } else {
    els.lineage.hidden = true;
  }

  if (entry.pwr != null && entry.hp != null) {
    els.stats.hidden = false;
    els.statPwr.textContent = String(awoken ? entry.awoken.pwr : entry.pwr);
    els.statHp.textContent = String(awoken ? entry.awoken.hp : entry.hp);
    if (entry.tier_roman) {
      els.statTierWrap.hidden = false;
      els.statTier.textContent = entry.tier_roman;
    } else {
      els.statTierWrap.hidden = true;
    }
  } else {
    els.stats.hidden = true;
  }

  els.idea.textContent = awoken ? entry.awoken.idea_plain : entry.idea_plain;

  if (entry.awoken) {
    els.awokenBtn.hidden = false;
    els.awokenBtn.classList.toggle("is-active", awoken);
    els.awokenBtn.setAttribute("aria-pressed", String(awoken));
  } else {
    els.awokenBtn.hidden = true;
  }

  const parts = [];
  if (entry.author) parts.push(entry.author);
  parts.push(`${state.activeIndex + 1} / ${state.filtered.length}`);
  els.footnote.textContent = parts.join(" · ");
}

function openInspect(idx, updateHash = true) {
  if (idx < 0 || idx >= state.filtered.length) return;
  state.activeIndex = idx;
  const entry = state.filtered[idx];
  state.inspectAwoken = state.gridAwoken && Boolean(entry.awoken);

  els.modal.hidden = false;
  document.body.classList.add("modal-open");
  updateInspectInfo(entry);

  if (!inspectRenderer) {
    inspectRenderer = new InspectRenderer(els.canvas);
  }
  inspectRenderer.targetTilt = { x: 0, y: 0 };
  inspectRenderer.targetEnergy = 0.85;
  inspectRenderer.start();
  inspectRenderer.setCard(entry, state.inspectAwoken);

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
  const cx = rect.left + rect.width * 0.5;
  const cy = rect.top + rect.height * 0.5;
  const halfW = rect.width * 0.38;
  const halfH = rect.height * 0.42;
  const relX = (e.clientX - cx) / halfW;
  const relY = (cy - e.clientY) / halfH;
  if (Math.abs(relX) <= 1.45 && Math.abs(relY) <= 1.45) {
    inspectRenderer.targetTilt.x = Math.max(-1, Math.min(1, relX));
    inspectRenderer.targetTilt.y = Math.max(-1, Math.min(1, relY));
    inspectRenderer.targetEnergy = 1.0;
  } else {
    inspectRenderer.targetTilt.x = 0;
    inspectRenderer.targetTilt.y = 0;
    inspectRenderer.targetEnergy = 0.75;
  }
}

els.canvasWrap.addEventListener("pointermove", updateInspectTiltFromEvent);
els.canvasWrap.addEventListener("pointerdown", (e) => {
  if (e.pointerType === "touch") {
    els.canvasWrap.setPointerCapture(e.pointerId);
  }
  updateInspectTiltFromEvent(e);
});
els.canvasWrap.addEventListener("pointerleave", () => {
  if (!inspectRenderer) return;
  inspectRenderer.targetTilt.x = 0;
  inspectRenderer.targetTilt.y = 0;
  inspectRenderer.targetEnergy = 0.75;
});
els.canvasWrap.addEventListener("pointerup", (e) => {
  if (!inspectRenderer || e.pointerType !== "touch") return;
  inspectRenderer.targetTilt.x = 0;
  inspectRenderer.targetTilt.y = 0;
  inspectRenderer.targetEnergy = 0.75;
});

els.closeBtn.addEventListener("click", closeInspect);
els.prevBtn.addEventListener("click", () => stepInspect(-1));
els.nextBtn.addEventListener("click", () => stepInspect(1));
els.modal.addEventListener("click", (e) => {
  if (e.target === els.modal) closeInspect();
});

els.awokenBtn.addEventListener("click", () => {
  const entry = state.filtered[state.activeIndex];
  if (!entry || !entry.awoken) return;
  state.inspectAwoken = !state.inspectAwoken;
  updateInspectInfo(entry);
  if (inspectRenderer) {
    inspectRenderer.setAwoken(entry, state.inspectAwoken);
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

els.gridAwokenBtn.addEventListener("click", () => {
  state.gridAwoken = !state.gridAwoken;
  els.gridAwokenBtn.classList.toggle("is-active", state.gridAwoken);
  els.gridAwokenBtn.setAttribute("aria-pressed", String(state.gridAwoken));
  renderGrid();
});

window.addEventListener("keydown", (e) => {
  if (els.modal.hidden) return;
  if (e.key === "Escape") closeInspect();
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

  // Order cleanly by color family -> card kind (units, fusions, tokens, auras) -> tier -> name
  state.manifest.cards.sort((a, b) => {
    const ca = COLOR_ORDER.indexOf(a.color);
    const cb = COLOR_ORDER.indexOf(b.color);
    if (ca !== cb) return (ca === -1 ? 99 : ca) - (cb === -1 ? 99 : cb);
    const ka = KIND_ORDER.indexOf(a.kind);
    const kb = KIND_ORDER.indexOf(b.kind);
    if (ka !== kb) return (ka === -1 ? 99 : ka) - (kb === -1 ? 99 : kb);
    const ta = a.tier ?? 99;
    const tb = b.tier ?? 99;
    if (ta !== tb) return ta - tb;
    return a.name.localeCompare(b.name);
  });

  const n = state.manifest.cards.length;
  els.count.textContent = `${n} Forged Card${n === 1 ? "" : "s"}`;

  renderAll();

  // Warm up off-thread WASM worker quietly after initial grid paint
  const warm = () => ensurePomWorker().postMessage({ type: "warmup" });
  if ("requestIdleCallback" in window) {
    requestIdleCallback(warm, { timeout: 1500 });
  } else {
    setTimeout(warm, 600);
  }

  // Deep-link support: arena.makscee.ru/codex/#reaper
  if (location.hash.length > 1) {
    const id = decodeURIComponent(location.hash.slice(1));
    const idx = state.filtered.findIndex((c) => c.id === id);
    if (idx >= 0) openInspect(idx, false);
  }
}

boot().catch((err) => {
  console.error(err);
  els.count.textContent = "Failed to load codex";
});
