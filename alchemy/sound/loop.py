"""Cuts one theme into a loop without a seam, small enough to live in the page: python3 alchemy/sound/loop.py
Theme 4 is the most even one. 182.8 s after 2:05 it plays the same bars again, so its end runs into its beginning."""
import subprocess, numpy as np, os
R = os.path.join(os.path.dirname(__file__), '../..')
SR, FROM, LONG, FADE = 48000, 125.76, 182.834, 4.0
x = np.frombuffer(subprocess.run(['ffmpeg', '-nostdin', '-v', 'error', '-i', f'{R}/game/assets/music/game theme 4.ogg', '-ac', '2', '-ar', str(SR), '-f', 'f32le', '-'], capture_output=True, check=True).stdout, np.float32).reshape(-1, 2)
a, f = int(FROM * SR), int(FADE * SR)
# The exact sample at which the two passages lie on top of each other.
m = x.mean(1); n = f; w = 2400; p = m[a:a + n]
best = max(range(-w, w, 4), key=lambda d: float(p @ m[a + int(LONG * SR) + d:a + int(LONG * SR) + d + n]))
L = int(LONG * SR) + best
u = np.linspace(0, np.pi / 2, f)[:, None]
out = x[a:a + L].copy()
out[:f] = out[:f] * np.sin(u) ** 2 + x[a + L:a + L + f] * np.cos(u) ** 2
subprocess.run(['ffmpeg', '-nostdin', '-v', 'error', '-y', '-f', 'f32le', '-ar', str(SR), '-ac', '2', '-i', '-', '-c:a', 'libopus', '-b:a', '56k', f'{R}/alchemy/sound/music.ogg'], input=out.tobytes(), check=True)
print('loop', L / SR, 'shift', best, os.path.getsize(f'{R}/alchemy/sound/music.ogg'))
