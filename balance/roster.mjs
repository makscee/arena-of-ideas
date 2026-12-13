import { readFileSync } from 'node:fs'

export const packet = JSON.parse(readFileSync(new URL('./cards.json', import.meta.url)))
export const cards = [null, ...packet.cards]
export const tiers = ['I', 'II', 'III', 'IV'].map((t) =>
  packet.cards.filter((c) => c.tier === t).map((c) => c.number),
)
export const tier = cards.map((c) => c && tiers.findIndex((ids) => ids.includes(c.number)))
export const colors = [...new Set(packet.cards.map((c) => c.color))]
