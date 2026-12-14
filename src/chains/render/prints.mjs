// Bake native 2x engraving textures and the shared Blackletter trim.
// Run from the repository root with Node and FFmpeg. No network or new art.
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'

const families = new Map(
  [
    ...readFileSync('balance/pool/cards.md', 'utf8').matchAll(
      /^\| [1-4] \| (\w+) \| ([\w ]+) \|/gm,
    ),
  ].map(([, family, name]) => [name.replaceAll(' ', ''), family]),
)
const inks = {
  Solar: ['412118', 'a55e23', 'efad51', 'ffe3a2'],
  Crimson: ['410f23', 'a02130', 'ed5940', 'ffbd87'],
  Emerald: ['09382f', '197052', '65c58c', 'd0efac'],
  Cobalt: ['172850', '265898', '68afe2', 'c8f2ff'],
  Violet: ['361947', '673790', 'bc7bde', 'f2d6ff'],
}
function rgb(hex) {
  return [...Buffer.from(hex, 'hex')]
}
const clamp = (x) => Math.max(0, Math.min(x, 1))
function mix(a, b, x) {
  return a.map((n, i) => n + (b[i] - n) * clamp(x))
}
function write(name, w, h, pixel) {
  const data = Buffer.alloc(w * h * 4)
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++) {
      const c = pixel(x, y)
      for (let i = 0; i < 4; i++)
        data[(y * w + x) * 4 + i] = Math.round(c[i] ?? 255)
    }
  execFileSync(
    'ffmpeg',
    [
      '-v',
      'error',
      '-y',
      '-f',
      'rawvideo',
      '-pix_fmt',
      'rgba',
      '-s',
      w + 'x' + h,
      '-i',
      '-',
      '-frames:v',
      '1',
      '-compression_level',
      '9',
      'assets/chains/' + name + '.png',
    ],
    { input: data },
  )
}
function read(file, filter, format) {
  return execFileSync(
    'ffmpeg',
    [
      '-v',
      'error',
      '-i',
      file,
      '-vf',
      filter,
      '-frames:v',
      '1',
      '-f',
      'rawvideo',
      '-pix_fmt',
      format,
      '-',
    ],
    { maxBuffer: 8000000 },
  )
}
function portrait(name, family, [cx, cy, width, power]) {
  const w = 388,
    h = 248
  const filter =
    "crop=w='min(iw*" +
    width / 100 +
    ",ih*194/124)':h='ow*124/194':x='iw*" +
    cx / 100 +
    "-ow/2':y='ih*" +
    cy / 100 +
    "-oh/2',scale=388:248:flags=lanczos"
  const luma = read('art/refs/chains/' + name + '.jpg', filter, 'gray')
  if (power < 0) for (let i = 0; i < luma.length; i++) luma[i] = 255 - luma[i]
  const sorted = Buffer.from(luma).sort()
  const pct = (p) => sorted[Math.floor(luma.length * p)]
  const low = pct(0.065),
    top = pct(0.99)
  // Place the midtones in shadow. Preserve fine lines and limit white paper.
  const gamma = Math.max(
    0.65,
    Math.min(
      3.2,
      Math.log(0.36) /
        Math.log(clamp((pct(0.52) - low) / Math.max(1, top - low))),
    ),
  )
  const palette = ['03040a', ...inks[family]].map(rgb)
  const exposure =
    {
      Barrier: 0.79,
      Bridge: 0.8,
      Hollow: 0.74,
      Oak: 0.79,
      Guardian: 0.85,
      Orchard: 0.84,
      Sculptor: 0.86,
      Thief: 0.86,
      Weaver: 0.84,
      Blacksmith: 0.86,
      Well: 1.04,
    }[name] ?? 1
  write(name, w, h, (x, y) => {
    const i = y * w + x,
      v = luma[i]
    const around =
      x > 2 && x < w - 3 && y > 2 && y < h - 3
        ? (luma[i - 3] + luma[i + 3] + luma[i - 3 * w] + luma[i + 3 * w]) / 4
        : v
    const light = clamp((v - low + 0.3 * (v - around)) / Math.max(1, top - low))
    const falloff =
      1 -
      0.46 * ((x / w - 0.5) ** 2 + (y / h - 0.5) ** 2) -
      0.18 * ((2 * y) / h - 1) ** 6
    const tone =
      exposure *
      light ** (0.68 * gamma + 0.32 * Math.abs(power)) *
      falloff *
      3.98
    const k = Math.min(3, Math.floor(tone))
    return mix(palette[k], palette[k + 1], tone - k)
  })
}

// The same five engraved flourishes used by the earlier tabletop.
const atlas = read(
  'crates/arena_card_render/src/grid/ornaments.png',
  'null',
  'rgba',
)
function frame(family, index) {
  const [ink, shade, rim, glint] = inks[family].map(rgb)
  write('Frame' + family, 396, 556, (x, y) => {
    const u = Math.min(x, 395 - x),
      v = Math.min(y, 555 - y)
    const edge = 16 - Math.hypot(Math.max(0, 16 - u), Math.max(0, 16 - v))
    if (edge < 0) return [0, 0, 0, 0]
    const metal = mix(
      shade,
      glint,
      0.47 + 0.35 * Math.cos((x + y * 1.35) / 78) + 0.12 * Math.cos(y * 0.11),
    )
    if (edge < 2) return mix(ink, metal, 0.45)
    if (edge < 5) return metal
    if (edge < 7) return [10, 8, 13]
    if (edge < 8) return mix(ink, metal, 0.72)
    if (u < 44 && v < 44) {
      const petal = (u - 14) * (v - 14)
      if (
        (u >= 15 && v >= 15 && petal < 40 && petal > 14) ||
        Math.abs(u - 13) + Math.abs(v - 13) < 5
      )
        return glint
    }
    if (y >= 311 && y < 357 && u >= 42 && u < 138) {
      const k =
        ((796 + 272 * index + Math.floor(((y - 311) * 96) / 46)) * 640 +
          272 +
          Math.floor(((u - 42) * 200) / 96)) *
        4
      return [...rim, atlas[k + 3]]
    }
    if ((y === 84 || y === 85 || y === 310 || y === 311) && u > 7)
      return mix(ink, metal, 0.7)
    return [0, 0, 0, 0]
  })
}
const ledger = readFileSync('art/SOURCES.md', 'utf8').split(
  '## Phosphor Open ·',
)[1]
const rows = [
  ...ledger.matchAll(/^\| `(\w+)` \| .*? \| .*? \| ([.\d -]+) \|$/gm),
]
if (rows.length !== 48 || families.size !== 48)
  throw Error('Expected the 48 signed prints')
for (const [, name, crop] of rows)
  portrait(name, families.get(name), crop.split(' ').map(Number))
Object.keys(inks).forEach(frame)

// A fixed sky keeps the table stable across rewind and resize. Stars are
// sparse so thin arrows and active highlights stay distinct at 720p.
let seed = 2525
const random = () =>
  (seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 4294967296
const stars = new Float32Array(1920 * 1080)
for (let i = 0; i < 1180; i++) {
  const x = 6 + Math.floor(random() * 1908),
    y = 6 + Math.floor(random() * 1068)
  const r = i % 14 === 0 ? 5 : 1.55,
    light = 20 + random() * 85
  for (let dy = -5; dy <= 5; dy++)
    for (let dx = -5; dx <= 5; dx++) {
      const dist = Math.hypot(dx, dy) + Math.abs(dx * dy)
      stars[x + dx + (y + dy) * 1920] += light * clamp(1 - dist / r) ** 2
    }
}
write('Firmament', 1920, 1080, (x, y) => {
  const radius = Math.hypot((x - 820) / 1230, (y - 370) / 830)
  const grain = (random() + random() - 1) * 4
  const glow = clamp(1 - radius) ** 1.4
  const star = stars[x + 1920 * y]
  return [
    4 + 9 * glow + grain + star * 0.76,
    5 + 14 * glow + grain + star * 0.83,
    12 + 29 * glow + grain + star,
  ]
})
