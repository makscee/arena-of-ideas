// Off-thread 2.5D POM portrait rasterizer using arena_card_render WASM.
// Keeps the main thread WebGL2 card tilt locked at 60-120fps with zero jank.

import init, { WasmForgeSession } from "./pkg/arena_card_render.js";

let session = null;
let initPromise = null;
let activeToken = 0;

function ensureSession() {
  if (initPromise) return initPromise;
  initPromise = (async () => {
    const [, tokensRes] = await Promise.all([init(), fetch("./ui_tokens.json")]);
    const tokensText = tokensRes.ok ? await tokensRes.text() : undefined;
    session = new WasmForgeSession(tokensText);
    return session;
  })();
  return initPromise;
}

self.onmessage = async (e) => {
  const msg = e.data;
  try {
    if (msg.type === "warmup") {
      await ensureSession();
      self.postMessage({ type: "ready" });
      return;
    }

    const sess = await ensureSession();

    if (msg.type === "load") {
      activeToken = msg.token;
      if (msg.plateBytes) {
        sess.set_relief_plate_png(new Uint8Array(msg.plateBytes));
      } else {
        sess.clear_relief_plate();
      }
      sess.set_chain(msg.chainJson);
      const rgba = sess.render_tilted(msg.tiltX, msg.tiltY);
      // Copy into a fresh transferable ArrayBuffer (WASM linear memory cannot be transferred)
      const out = new Uint8Array(rgba);
      self.postMessage(
        {
          type: "frame",
          token: msg.token,
          width: sess.portrait_width(),
          height: sess.portrait_height(),
          buffer: out.buffer,
        },
        [out.buffer],
      );
      return;
    }

    if (msg.type === "tilt") {
      if (msg.token !== activeToken) return;
      const rgba = sess.render_tilted(msg.tiltX, msg.tiltY);
      const out = new Uint8Array(rgba);
      self.postMessage(
        {
          type: "frame",
          token: msg.token,
          width: sess.portrait_width(),
          height: sess.portrait_height(),
          buffer: out.buffer,
        },
        [out.buffer],
      );
    }
  } catch (err) {
    self.postMessage({
      type: "error",
      token: msg.token ?? activeToken,
      message: String(err?.message || err),
    });
  }
};
